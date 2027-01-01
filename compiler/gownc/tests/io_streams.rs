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
