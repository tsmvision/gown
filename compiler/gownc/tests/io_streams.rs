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
