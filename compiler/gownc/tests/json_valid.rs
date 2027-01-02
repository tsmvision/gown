use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn validation_shares_a_byte_window_and_returns_a_boolean() {
    let src = r#"package main
import j "encoding/json"
func inspect(d &[]byte) bool { return j.Valid(d) }
func main() {
    data := []byte{255, 49, 50}
    result := inspect(data[1:])
    data[0] = 32
    if result { j.Valid(data) }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call i64 @gown.json.Valid("));
    assert!(ir.contains("call i64 @gown.json.scanString("));
    assert!(ir.contains("call i64 @gown.json.scanNumber("));
    assert!(!ir.contains("call %error @gown.json.Unmarshal("));
}

#[test]
fn reject_invalid_validation_calls_before_ir() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jvalid-args.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalid-borrow.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalid-moved.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jvalid-private.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jvalid-result.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalid-string.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalid-type.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalid-write.gown"),
            5,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
