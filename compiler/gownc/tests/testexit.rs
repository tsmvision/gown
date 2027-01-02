use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn a_test_exit_unwinds_helpers_but_keeps_the_harness() {
    let src = include_str!("../../../tests/stdlib/testexit-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 6);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        let main = ir
            .split_once("define i32 @main() {")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(!main.contains("testStopped"));
        assert!(main.contains(".Skipped("));
        assert!(ir.contains("call i64 @gown.internal.testStoppedTB("));
    }
    let ordinary = include_str!("../../../tests/pass/go-testexit.gown");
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
    emit_llvm(include_str!("../../../tests/stdlib/testexit.gown")).unwrap();
    let regular = "package main\nimport \"testing\"\nfunc note(t &mut testing.T) { t.Log(\"ok\") }\nfunc result(t &mut testing.T) bool { note(t); return t.Failed() }\nfunc main() {}";
    check(regular).unwrap();
}

#[test]
fn wrong_testexit_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testexit-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testexit-failnow.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testexit-fatal.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testexit-message.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testexit-skipped.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testexit-alias.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testexit-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testexit-result.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/testexit-forward.gown"),
            7,
            "E205",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
