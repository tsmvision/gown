use gownc::{check, emit_llvm};

#[test]
fn inspection_rejects_non_errors_missing_targets_and_deferred_calls() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/unwrap-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-wrong.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-type.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-missing.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-package.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/unwrap-member.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-arguments.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-value.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/unwrap-defer.gown"),
            5,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn unwrap_links_even_without_a_constructor_and_needs_no_allocation() {
    use gownc::{emit_llvm_with, Options};
    let ir = emit_llvm_with(
        r#"package main
import "errors"
func Unwrap(err error) error { return errors.Unwrap(err) }
func Same(err error) (error, bool) { return errors.AsType[error](err) }
"#,
        Options {
            library: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(ir.contains("define internal %error @gown.errors.Unwrap("));
    assert!(!ir.contains("@calloc"));
}

#[test]
fn inspection_evaluates_the_input_once_and_uses_descriptor_identity() {
    let src = include_str!("../../../tests/pass/go-error-inspection.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call %error @gown.issue(").count(), 1);
    for suffix in ["", ".hex", ".ascii85", ".base32", ".base64"] {
        assert!(ir.contains(&format!("call i64 @gown.errors.As{suffix}(")));
    }
    assert!(!ir.contains("gown.errors.AsType"));
}
