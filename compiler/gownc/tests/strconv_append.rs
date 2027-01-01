use gownc::{check, emit_llvm};

#[test]
fn conversion_types_and_destinations_are_checked_before_ir() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/append-number-base.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/append-number-float.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/append-number-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/append-number-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/append-number-uint.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/append-number-view.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/quote-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/quote-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/quote-rune.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/quote-target.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/quote-unquote.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/quote-utf.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/quote-view.gown"),
            6,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn alloc_profile_can_quote_unicode_and_append_integers_without_float_services() {
    use gownc::{emit_llvm_with, Options, Profile};
    let options = Options {
        profile: Profile::Alloc,
        library: true,
        ..Options::default()
    };
    let src = r#"package main
import s "strconv"
func Encode(dst []byte, text &string) []byte {
    dst = s.AppendInt(dst, -9, 2)
    return s.AppendQuote(dst, text)
}
func Decode(text &string) (string, error) { return s.Unquote(text) }
"#;
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("@gown.strconv.AppendInt("));
    assert!(ir.contains("@gown.strconv.AppendQuote("));
    assert!(!ir.contains("@gown.strconv.AppendFloat("));
    assert!(!ir.contains("@gown.internal.printDecimal("));
}

#[test]
fn appending_magnitudes_does_not_construct_a_string() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-append-numbers.gown")).unwrap();
    let body = ir
        .split("define internal %buf @gown.strconv.AppendUint(")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert!(!body.contains("formatMagnitude") && !body.contains("decodedText"));
}
