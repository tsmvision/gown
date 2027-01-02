use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn compiled_patterns_own_their_program_and_only_borrow_the_search_input() {
    let src = r#"package main
import rx "regexp"
func makePattern(s &string) (rx.Regexp, error) { return rx.Compile(s) }
func main() {
    pattern := "a|b"
    r, err := makePattern(pattern)
    if err != nil { return }
    pattern = "x"
    text := []byte{97}
    if !r.Match(text) { return }
    text[0] = 98
    if !r.Match(text) || r.String() == pattern { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let e = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.regexp.Compile("));
    assert!(ir.contains("call i64 @gown.regexp.step("));
    assert!(!ir.contains("declare i64 @gown.regexp.step("));
}

#[test]
fn malformed_dynamic_patterns_have_an_error_result() {
    let src = r#"package main
import "regexp"
func accept(s &string) (bool, error) { return regexp.MatchString("[", s) }
func main() {
    ok, err := accept("text")
    if ok || err == nil { return }
}"#;
    check(src).unwrap();
    assert!(emit_llvm(src)
        .unwrap()
        .contains("@gown.regexp.MatchString("));
}

#[test]
fn reject_private_program_state_invalid_call_types_and_live_borrows() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/rem-access.gown"),
            5,
            "E101",
        ),
        (include_str!("../../../tests/fail/rem-arg.gown"), 5, "E102"),
        (
            include_str!("../../../tests/fail/rem-arity.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rem-assign.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rem-badret.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rem-borrow.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rem-buffer.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rem-count.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rem-field.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rem-hidden.gown"),
            4,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rem-input.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rem-method.gown"),
            5,
            "E102",
        ),
        (include_str!("../../../tests/fail/rem-mode.gown"), 5, "E102"),
        (
            include_str!("../../../tests/fail/rem-moved.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rem-owner.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rem-private.gown"),
            4,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rem-readonly.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rem-source.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rem-state.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rem-string.gown"),
            4,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
