use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn attributes_validate_keys_and_values_through_both_receivers() {
    let src = include_str!("../../../tests/stdlib/testattr-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 2);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        assert!(ir.contains("store ptr @gown.method.0.Attr,"));
        assert!(ir.contains("call i64 @gown.unicode.IsSpace("));
        assert!(ir.contains("call %buf @gown.strconv.Quote("));
    }
    let ordinary = include_str!("../../../tests/pass/go-testattr.gown");
    for source in [
        ordinary.to_owned(),
        ordinary
            .replace("\"testing\"", "unit \"testing\"")
            .replace("testing.", "unit."),
    ] {
        emit_llvm(&source).unwrap();
    }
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
    let forged = ordinary.replace(
        "t.Attr(\"last\", \"value\")",
        "t.Attr(\"last\", \"value\", 1, 2)",
    );
    assert!(check(&forged)
        .unwrap_err()
        .message
        .contains("testing.TB.Attr expects 2"));
    emit_llvm(include_str!("../../../tests/stdlib/testattr.gown")).unwrap();
}

#[test]
fn wrong_testattr_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testattr-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testattr-position.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testattr-key.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testattr-value.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testattr-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testattr-escape.gown"),
            8,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
