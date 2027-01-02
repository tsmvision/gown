use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn cleanup_uses_an_owned_callback_and_does_not_expose_handles() {
    let src = include_str!("../../../tests/stdlib/testcleanup-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 4);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        assert!(ir.contains("call void @gown.internal.testing.pushTB("));
        assert!(ir.contains("call void @gown.internal.testing.invokeCleanup("));
        assert!(ir.contains("call void @once.release(ptr %object)"));
    }
    let ordinary = include_str!("../../../tests/pass/go-testcleanup.gown");
    let alias = ordinary
        .replace("\"testing\"", "tlib \"testing\"")
        .replace("testing.", "tlib.");
    emit_llvm(&alias).unwrap();
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                ordinary,
                Options {
                    profile,
                    ..Options::default()
                }
            )
            .unwrap_err()
            .code,
            "E302"
        );
    }
    emit_llvm(include_str!("../../../tests/stdlib/testcleanup.gown")).unwrap();
    let bad = include_str!("../../../tests/fail/testcleanup-retain.gown");
    assert!(check(bad)
        .unwrap_err()
        .message
        .contains("stored callback could outlive"));
    let other="package main\ntype Item struct { n int }\nfunc (t &mut Item) Cleanup() { t.n = 1 }\nfunc main() { var t Item; t.Cleanup() }";
    assert!(!emit_llvm(other).unwrap().contains("internal.testing.push"));
}

#[test]
fn wrong_testcleanup_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testcleanup-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-value.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-alias.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-direct.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-field.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-invoke.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-borrow.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-payload.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-defer.gown"),
            7,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-worker.gown"),
            7,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-self.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/testcleanup-retain.gown"),
            6,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
