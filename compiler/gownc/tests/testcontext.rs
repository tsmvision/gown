use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn returned_context_and_cancel_reference_share_one_signal() {
    // Testing is the only import. Calling methods on the returned context
    // must not require spelling an unrelated context import.
    let src = include_str!("../../../tests/stdlib/testcontext-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 4);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        assert!(ir.contains("call ptr @gown.internal.testing.testContext("));
        let stop = ir
            .find("call void @gown.internal.testing.cancelTestContext(")
            .unwrap();
        let run = ir
            .find("call void @gown.internal.testing.invokeCleanup(")
            .unwrap();
        assert!(stop < run);
    }
    let ordinary = include_str!("../../../tests/pass/go-testcontext.gown");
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
    emit_llvm(include_str!("../../../tests/stdlib/testcontext.gown")).unwrap();
    let other="package main\ntype Item struct { n int }\nfunc (t &Item) Context() int { return t.n }\nfunc main() { var t Item; println(t.Context()) }";
    assert!(!emit_llvm(other)
        .unwrap()
        .contains("internal.testing.testContext"));
}

#[test]
fn wrong_testcontext_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testcontext-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcontext-alias.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testcontext-secret.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcontext-create.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcontext-cancel.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testcontext-send.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcontext-close.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcontext-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testcontext-worker.gown"),
            7,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
