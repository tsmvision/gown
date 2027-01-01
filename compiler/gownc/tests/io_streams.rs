use gownc::{check, emit_llvm};

#[test]
fn exact_reads_bounded_copies_and_specialized_writers() {
    let src = include_str!("../../../tests/pass/go-io.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "io.ReadAtLeast",
        "io.ReadFull",
        "io.CopyN",
        "io.WriteString",
        "bytes.Buffer.ReadFrom",
        "bytes.copyViaWriteTo",
        "bytes.Buffer.WriteString",
    ] {
        assert!(
            ir.contains(&format!("call {{ i64, %error }} @gown.{name}(")),
            "{name}"
        );
    }
    assert!(ir.contains("@gown.io.ReadAll("));
    let aliased = r#"package main
import (stream "io"; "bytes")
func main() { var b bytes.Buffer; stream.WriteString(&mut b, "text") }"#;
    let ir = emit_llvm(aliased).unwrap();
    assert!(ir.contains("call { i64, %error } @gown.bytes.Buffer.WriteString("));
}

#[test]
fn both_streams_and_the_destination_require_exclusive_access() {
    let example = include_str!("../../../tests/fail/io-read-dst.gown");
    let err = check(example).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E203", 7));
    assert_eq!(emit_llvm(example).unwrap_err(), err);
    for (body, code) in [
        ("io.ReadAll(r)", "E203"),
        ("v:=b.Bytes(); io.ReadAll(&mut b); println(len(v))", "E201"),
        ("io.ReadAtLeast(&mut r, &mut raw, 1)", "E201"),
        ("io.ReadFull(&mut r, &mut raw)", "E201"),
        ("io.CopyN(&mut b, &mut b, 2)", "E201"),
        ("io.Copy(&mut b, &mut b)", "E201"),
        ("io.WriteString(b, \"text\")", "E203"),
        (
            "v:=b.Bytes(); io.WriteString(&mut b, \"text\"); println(len(v))",
            "E201",
        ),
        ("io.CopyN(&mut b, &mut r, false)", "E102"),
    ] {
        let src = format!(
            r#"package main
import ("io"; "bytes")
func main() {{
    var b bytes.Buffer
    raw:=[]byte{{1,2,3}}
    r:=bytes.NewReader(raw)
    {body}
}}"#
        );
        let err = check(&src).expect_err(&src);
        assert_eq!(err.code, code, "{body}: {err}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}

#[test]
fn stream_adapters_retain_all_endpoints_until_the_final_indirect_use() {
    let src = include_str!("../../../tests/pass/go-io-readers.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %io.reader @gown.io.LimitReader("));
    assert!(ir.contains("call %io.reader @gown.io.TeeReader("));
    assert!(ir.contains("call { i64, %error } @gown.bytes.copyN("));
    let fixture = include_str!("../../../tests/fail/tee-writer.gown");
    let err = check(fixture).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E201", 9));
    assert_eq!(emit_llvm(fixture).unwrap_err(), err);

    let program = |body: &str| {
        format!(
            r#"package main
import ("io"; "bytes"; "bufio")
func nested(src &mut io.Reader, out &mut io.Writer, data &mut []byte) {{
    t:=io.TeeReader(src,out)
    t.Read(data)
    out.Write(data)
}}
func main() {{
    var out bytes.Buffer
    data:=[]byte{{1,2,3}}
    dst:=make([]byte, 2)
    src:=bytes.NewReader(data)
    {body}
}}"#
        )
    };
    for body in [
        "t:=io.TeeReader(&mut src,&mut out); l:=io.LimitReader(&mut t,1); l.Read(&mut dst); out.Reset(); data[0]=2",
        "r:=io.LimitReader(&mut src,1); nested(&mut r,&mut out,&mut dst); src.ReadByte()",
        "t:=io.TeeReader(&mut src,&mut out); scan:=bufio.NewScanner(&mut t); scan.Scan(); out.Reset()",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    for (body, code) in [
        ("t:=io.TeeReader(&mut src,&mut out); out.Reset(); t.Read(&mut dst)", "E201"),
        ("t:=io.TeeReader(&mut src,&mut out); src.ReadByte(); t.Read(&mut dst)", "E201"),
        ("t:=io.TeeReader(&mut src,&mut out); scan:=bufio.NewScanner(&mut t); out.Reset(); scan.Scan()", "E201"),
        ("t:=io.TeeReader(&mut src,&mut out); l:=io.LimitReader(&mut t,2); data[0]=3; l.Read(&mut dst)", "E201"),
        ("t:=io.TeeReader(&mut src,&mut out); io.Copy(&mut out,&mut t)", "E201"),
        ("r:=io.LimitReader(&mut src, 1); src.ReadByte(); r.Read(&mut dst)", "E201"),
        ("r:=io.LimitReader(&mut src, 1); r.Read(&mut data)", "E201"),
        ("t:=io.TeeReader(&mut out,&mut out); t.Read(&mut dst)", "E201"),
        ("t:=io.TeeReader(&mut src,&mut out); moved:=t; moved.Read(&mut dst)", "E205"),
        ("r:=io.LimitReader(&mut src,1); defer r.Read(&mut dst)", "E206"),
        ("r:=io.LimitReader(&mut src,1); go func(){ r.Read(&mut dst) }()", "E207"),
        ("io.LimitReader(src,1)", "E203"),
        ("io.TeeReader(&mut src,out)", "E203"),
    ] {
        let src = program(body);
        let err = check(&src).expect_err(&src);
        assert_eq!(err.code, code, "{body}: {err}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
    let bad = program("").replace(
        "t.Read(data)\n    out.Write(data)",
        "out.Write(data)\n    t.Read(data)",
    );
    assert_eq!(check(&bad).unwrap_err().code, "E201");
}

#[test]
fn section_reads_retain_transitive_input_and_project_method_sets() {
    let fixture = include_str!("../../../tests/pass/go-section.gown");
    let ir = emit_llvm(fixture).unwrap();
    assert!(ir.contains("call %io.section @gown.io.NewSectionReader("));
    assert!(ir.contains("%iface.from"));
    let bad = include_str!("../../../tests/fail/section-source.gown");
    let err = check(bad).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E201", 9));
    assert_eq!(emit_llvm(bad).unwrap_err(), err);

    let code = |body: &str| {
        format!(
            r#"package main
import ("io"; "bytes")
func sizeOf(s &io.SectionReader) int {{ return s.Size() }}
func main() {{
    raw:=[]byte{{1,2,3}}
    src:=bytes.NewReader(raw)
    dst:=make([]byte,2)
    {body}
}}"#
        )
    };
    for body in [
        "a:=io.NewSectionReader(src,0,2); b:=io.NewSectionReader(src,1,2); a.Read(&mut dst); b.Read(&mut dst); raw[0]=0",
        "s:=io.NewSectionReader(src,0,3); println(sizeOf(s)); s.ReadAt(&mut dst,0); src.ReadByte()",
    ] {
        emit_llvm(&code(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    for (body, reason) in [
        ("a:=io.NewSectionReader(src,0,2); a.Read(&mut raw)", "E201"),
        (
            "a:=io.NewSectionReader(src,0,2); src.ReadByte(); a.Size()",
            "E201",
        ),
        ("a:=io.NewSectionReader(src,0,2); a.ReadAt(dst,0)", "E203"),
        ("a:=io.NewSectionReader(src,0,2); b:=a; b.Size()", "E205"),
        (
            "var b bytes.Buffer; a:=io.NewSectionReader(b,0,2); a.Size()",
            "E102",
        ),
    ] {
        let s = code(body);
        let err = check(&s).expect_err(&s);
        assert_eq!(err.code, reason, "{body}: {err}");
        assert_eq!(emit_llvm(&s).unwrap_err(), err);
    }
}

#[test]
fn composed_io_interfaces_expose_the_tagged_methods() {
    let src = r#"package main
import "io"
func closers(a &mut io.Closer, b &mut io.ReadCloser, c &mut io.WriteCloser) {
    a.Close(); b.Close(); c.Close()
}
func rw(r &mut io.ReadWriter, dst &mut []byte) { r.Read(dst); r.Write(dst) }
func closeBoth(r &mut io.ReadWriteCloser, dst &mut []byte) {
    rw(r,dst); r.Close()
}
func at(w &mut io.WriterAt, p &[]byte) { w.WriteAt(p,1) }
func seek(w &mut io.WriteSeeker, p &[]byte) { w.Seek(0,0); w.Write(p) }
func both(w &mut io.ReadWriteSeeker, dst &mut []byte) { w.Read(dst); seek(w,dst) }
func scanners(r &mut io.RuneReader, b &mut io.ByteReader) { r.ReadRune(); b.ReadByte() }
func main() {}"#;
    emit_llvm(src).unwrap();
    let shared = src.replace("&mut io.WriteSeeker", "&io.WriteSeeker");
    assert_eq!(check(&shared).unwrap_err().code, "E102");
    let missing = src.replace("io.ReadWriteCloser", "io.ReadCloser");
    assert_eq!(check(&missing).unwrap_err().code, "E102");
}

#[test]
fn every_endpoint_in_a_nested_stream_remains_borrowed() {
    let src = include_str!("../../../tests/pass/go-multi.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call { i64, %error, i64 } @gown.io.multiRead("));
    assert!(ir.contains("call { i64, %error } @gown.io.multiWrite("));
    let bad = include_str!("../../../tests/fail/multi-source.gown");
    let err = check(bad).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E201", 9));
    assert_eq!(emit_llvm(bad).unwrap_err(), err);
    let program = |body: &str| {
        format!(
            r#"package main
import ("io"; "bytes")
func main() {{
    var a bytes.Buffer
    var b bytes.Buffer
    var c bytes.Buffer
    data:=[]byte{{1,2,3}}
    {body}
}}"#
        )
    };
    for body in [
        "w:=io.MultiWriter(&mut a,&mut b,&mut c); w.Write(data); b.Reset()",
        "r:=io.MultiReader(&mut a,&mut b); r.Read(&mut data); b.Reset()",
        "r:=io.MultiReader(&mut a); w:=io.MultiWriter(&mut b,&mut c); t:=io.TeeReader(&mut r,&mut w); t.Read(&mut data); c.Reset()",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    for (body, reason) in [
        ("w:=io.MultiWriter(&mut a,&mut b,&mut c); b.Reset(); w.Write(data)", "E201"),
        ("w:=io.MultiWriter(&mut a,&mut b); m:=io.MultiWriter(&mut c,&mut w); b.Reset(); m.Write(data)", "E201"),
        ("r:=io.MultiReader(&mut a,&mut b); l:=io.LimitReader(&mut r,2); b.Reset(); l.Read(&mut data)", "E201"),
        ("w:=io.MultiWriter(&mut b,&mut c); t:=io.TeeReader(&mut a,&mut w); c.Reset(); t.Read(&mut data)", "E201"),
        ("r:=io.MultiReader(&mut a,&mut b); r.Read(&mut data); b.Reset(); r.Read(&mut data)", "E201"),
        ("r:=io.MultiReader(&mut a,&mut b); r.Read(&mut data); a.Reset(); r.Read(&mut data)", "E201"),
        ("r:=io.MultiReader(&mut a,&mut b,&mut a); r.Read(&mut data)", "E201"),
        ("w:=io.MultiWriter(&mut a,b); w.Write(data)", "E203"),
        ("w:=io.MultiWriter(&mut a); v:=w; v.Write(data)", "E205"),
        ("r:=io.MultiReader(&mut a); v:=r; v.Read(&mut data)", "E205"),
    ] {
        let s = program(body);
        let err = check(&s).expect_err(&s);
        assert_eq!(err.code, reason, "{body}: {err}");
        assert_eq!(emit_llvm(&s).unwrap_err(), err);
    }
}
