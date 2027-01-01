use gownc::{check, emit_llvm};

#[test]
fn case_tables_are_closed_and_inputs_are_shared() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/special-callback.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/special-fake.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/special-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/special-rune.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/special-shadow.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/special-table.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/special-type.gown"),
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
fn aliases_resolve_table_methods_before_the_map_call() {
    let src = include_str!("../../../tests/pass/go-special-case.gown");
    let ir = emit_llvm(src).unwrap();
    for method in ["ToUpper", "ToLower", "ToTitle"] {
        for locale in ["TurkishCase", "AzeriCase"] {
            let call =
                format!("@gown.strings.{method}Special(ptr @gown.unicode.{locale}.{method},");
            assert!(ir.contains(&call), "{call}");
        }
    }
    let wrong = src.replace("u.TurkishCase.ToLower(73)", "u.TurkishCaseToLower(73)");
    let err = check(&wrong).unwrap_err();
    assert_eq!(err.code, "E101");
    assert_eq!(emit_llvm(&wrong).unwrap_err(), err);
}

#[test]
fn scalar_case_operations_require_no_allocator() {
    use gownc::{emit_llvm_with, Options, Profile};
    let src =
        "package main\nimport u \"unicode\"\nfunc f(r int) int { return u.AzeriCase.ToUpper(r) }";
    let ir = emit_llvm_with(
        src,
        Options {
            library: true,
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(ir.contains("@gown.unicode.AzeriCase.ToUpper("));
    assert!(!ir.contains("@calloc"));
}
