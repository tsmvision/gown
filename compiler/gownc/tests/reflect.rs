use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn reflection_keeps_types_distinct_and_evaluates_both_arguments_once() {
    let src = include_str!("../../../tests/pass/go-reflect.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.visit(").count(), 4);
    assert!(ir.contains("call i64 @gown.string.equal("));
    assert!(!gownc::is_local_package_path("reflect"));
    let alias = src
        .replace("\"reflect\"", "r \"reflect\"")
        .replace("reflect.", "r.");
    assert_eq!(ir, emit_llvm(&alias).unwrap());
    let alloc = Options {
        profile: Profile::Alloc,
        ..Default::default()
    };
    check_with(src, alloc).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..Default::default()
    };
    assert_eq!(check_with(src, core).unwrap_err().code, "E302");
}

#[test]
fn reflection_requires_a_live_input_and_an_opaque_type_descriptor() {
    let src = include_str!("../../../tests/fail/reflect-moved.gown");
    let d = check(src).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E204", 8));
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    for (body, code) in [
        ("t := reflect.TypeOf()", "E102"),
        ("t := reflect.TypeOf(1, 2)", "E102"),
        ("ok := reflect.DeepEqual(nil)", "E102"),
        ("var t reflect.Type = 1", "E102"),
        ("t := reflect.TypeOf(1); t += 1", "E102"),
        ("t := reflect.TypeOf(0); if t == 0 {}", "E102"),
        ("t := reflect.TypeOf([]byte{1})", "E102"),
        ("ok := reflect.DeepEqual([]int{1}, []int{1})", "E102"),
        (
            "s := \"x\"; moved := s; ok := reflect.DeepEqual(nil, s)",
            "E204",
        ),
    ] {
        let program = format!("package main\nimport \"reflect\"\nfunc main() {{ {body} }}");
        let err = check(&program).expect_err(body);
        assert_eq!(err.code, code, "{body}: {err}");
        assert_eq!(emit_llvm(&program).unwrap_err(), err);
    }
}
