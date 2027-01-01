use gownc::{check, emit_llvm};

#[test]
fn cmp_or_rejects_invalid_types_and_moved_inputs() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/or-duplicate.gown"),
            6,
            "E204",
        ),
        (include_str!("../../../tests/fail/or-empty.gown"), 5, "E102"),
        (
            include_str!("../../../tests/fail/or-explicit.gown"),
            6,
            "E102",
        ),
        (include_str!("../../../tests/fail/or-mixed.gown"), 5, "E102"),
        (include_str!("../../../tests/fail/or-moved.gown"), 7, "E204"),
        (include_str!("../../../tests/fail/or-slice.gown"), 6, "E102"),
        (
            include_str!("../../../tests/fail/or-spread.gown"),
            6,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn ordinary_comparisons_and_scalar_choices_stay_allocation_free() {
    use gownc::{emit_llvm_with, Options, Profile};
    let src = r#"package main
import "cmp"
func choose(a, b int) int { return cmp.Or(0, a, b) }
func pick(a uint32) uint32 { return cmp.Or[uint32](0, a) }
func enabled(a bool) bool { return cmp.Or(a, false) }
"#;
    for profile in [Profile::Core, Profile::Alloc, Profile::Std] {
        let ir = emit_llvm_with(
            src,
            Options {
                library: true,
                profile,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(ir.contains("@gown.cmp.orUint32("));
        assert!(!ir.contains("cmp.orTexts"));
        assert!(!ir.contains("@calloc"));
    }
}

#[test]
fn cmp_or_evaluates_each_argument_once_and_uses_private_helpers() {
    let src = include_str!("../../../tests/pass/go-cmp-or.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.step(").count(), 3);
    assert!(ir.contains("call %buf @gown.cmp.orTexts("));
    let bad = src.replace("c.Or(1)", "c.orInt(1, 2)");
    let err = check(&bad).unwrap_err();
    assert_eq!(err.code, "E101");
    assert_eq!(emit_llvm(&bad).unwrap_err(), err);
}
