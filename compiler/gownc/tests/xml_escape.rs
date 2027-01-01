use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn xml_borrows_the_writer_and_arbitrary_input_only_during_escape() {
    let src = r#"package main
import (
    x "encoding/xml"
    "io"
)
type Counter struct { Size int }
func (c &mut Counter) Write(data &[]byte) (int, error) {
    c.Size += len(data)
    return len(data), nil
}
func write(dst &mut io.Writer, data &[]byte) error {
    return x.EscapeText(dst, data)
}
func main() {
    var out Counter
    data := []byte{1, 34, 38, 63, 255}
    err := write(&mut out, data[1:])
    x.Escape(&mut out, data)
    data[0] = 65
    out.Size = 0
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 3));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %error @gown.xml.EscapeText("));
    assert!(ir.contains("call void @gown.xml.Escape("));
    assert!(ir.contains("@gown.utf8.DecodeRune("));
    assert!(!gownc::is_local_package_path("encoding/xml"));
}

#[test]
fn reject_xml_aliases_and_invalid_arguments_before_emitting_code() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/xml-alias.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xml-arity.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/xml-exclusive.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xml-moved.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/xml-private.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/xml-receiver.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/xml-retained.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xml-source.gown"),
            9,
            "E102",
        ),
        (include_str!("../../../tests/fail/xml-type.gown"), 9, "E102"),
        (include_str!("../../../tests/fail/xml-void.gown"), 9, "E102"),
        (
            include_str!("../../../tests/fail/xml-write.gown"),
            9,
            "E203",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
