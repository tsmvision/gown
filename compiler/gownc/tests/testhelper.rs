use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn only_user_helpers_lending_the_state_get_frames() {
    let src = include_str!("../../../tests/stdlib/testhelper-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 7);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        let enter = ir.matches("call void @gown.testing.enterFrame(").count();
        assert!(enter > 0);
        assert_eq!(
            enter,
            ir.matches("call void @gown.testing.leaveFrame(").count()
        );
        assert!(ir.contains("store ptr @gown.method.0.Helper,"));
        let main = ir
            .split_once("define i32 @main() {")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(!main.contains("call void @gown.testing.enterFrame("));
    }
    let plain = emit_llvm(include_str!("../../../tests/pass/go-testtb.gown")).unwrap();
    assert!(!plain.contains("call void @gown.testing.enterFrame("));
    let ordinary = include_str!("../../../tests/pass/go-testhelper.gown");
    let alias = ordinary
        .replace("\"testing\"", "tlib \"testing\"")
        .replace("testing.", "tlib.");
    let ir = emit_llvm(&alias).unwrap();
    assert!(ir.contains("call void @gown.testing.enterFrame(ptr %test.state."));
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
    emit_llvm(include_str!("../../../tests/stdlib/testhelper.gown")).unwrap();
}

#[test]
fn wrong_testhelper_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testhelper-args.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testhelper-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testhelper-leave.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testhelper-depth.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testhelper-mark.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testhelper-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testhelper-escape.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/testhelper-borrow.gown"),
            5,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testhelper-arity.gown"),
            5,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
