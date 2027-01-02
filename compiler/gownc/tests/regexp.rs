use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn regular_expression_packages_use_checked_standard_imports() {
    for path in ["regexp", "regexp/syntax"] {
        assert!(gownc::standard_packages().any(|p| p == path));
        assert!(!gownc::is_local_package_path(path));
    }
    let src = r#"package main
import (re "regexp"; rx "regexp/syntax")
func main() {
    quoted := re.QuoteMeta("a|b")
    r := rx.Inst{Op: rx.InstRune, Out: 1, Arg: rx.FoldCase, Rune: []int{97}}
    if !r.MatchRune(65) || len(quoted) != 4 { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let e = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %buf @gown.regexp.QuoteMeta("));
    assert!(ir.contains("call i64 @gown.unicode.SimpleFold("));
}

#[test]
fn unknown_instruction_method_preserves_the_callers_spelling() {
    let src = include_str!("../../../tests/fail/re-unknown.gown");
    let d = check(src).unwrap_err();
    assert!(d.message.contains("i.MatchByte"), "{d}");
    assert!(!d.message.contains("method."));
}

#[test]
fn regexp_rejects_mistyped_flags_moved_buffers_and_conflicting_loans() {
    for (src, line, code) in [
        (include_str!("../../../tests/fail/re-arity.gown"), 7, "E102"),
        (
            include_str!("../../../tests/fail/re-borrow.gown"),
            9,
            "E201",
        ),
        (include_str!("../../../tests/fail/re-bytes.gown"), 8, "E102"),
        (
            include_str!("../../../tests/fail/re-context.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/re-duplicate.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/re-exclusive.gown"),
            8,
            "E102",
        ),
        (include_str!("../../../tests/fail/re-field.gown"), 9, "E201"),
        (include_str!("../../../tests/fail/re-flags.gown"), 7, "E202"),
        (
            include_str!("../../../tests/fail/re-hidden.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/re-literal.gown"),
            8,
            "E102",
        ),
        (include_str!("../../../tests/fail/re-loan.gown"), 9, "E201"),
        (include_str!("../../../tests/fail/re-match.gown"), 8, "E102"),
        (include_str!("../../../tests/fail/re-mode.gown"), 7, "E102"),
        (include_str!("../../../tests/fail/re-move.gown"), 9, "E204"),
        (include_str!("../../../tests/fail/re-moved.gown"), 9, "E204"),
        (include_str!("../../../tests/fail/re-rune.gown"), 8, "E102"),
        (
            include_str!("../../../tests/fail/re-special.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/re-unknown.gown"),
            8,
            "E101",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
