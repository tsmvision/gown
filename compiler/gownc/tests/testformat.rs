use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn only_bundled_test_receivers_pack_integer_arguments() {
    let src = include_str!("../../../tests/stdlib/testformat-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 4);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        assert!(ir.contains("call %buf @gown.fmt.Sprintf("));
        assert!(ir.contains("call i64 @gown.internal.testStoppedTB("));
    }
    let ordinary = include_str!("../../../tests/pass/go-testformat.gown");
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
    emit_llvm(include_str!("../../../tests/stdlib/testformat.gown")).unwrap();
    let regular = "package main\ntype Item struct { n int }\nfunc (t &mut Item) Fatalf() { t.n = 1 }\nfunc main() { var t Item; t.Fatalf() }";
    let ir = emit_llvm(regular).unwrap();
    assert!(!ir.contains("testStopped"));
    let mixed = include_str!("../../../tests/fail/testformat-mix.gown");
    assert!(check(mixed)
        .unwrap_err()
        .message
        .contains("format string and one expanded integer slice"));
}

#[test]
fn wrong_testformat_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testformat-format.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-skip.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-fatal.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-boolean.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-alias.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testformat-move.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/testformat-mix.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testformat-spread.gown"),
            8,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
