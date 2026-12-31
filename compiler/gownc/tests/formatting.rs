use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn formatted_strings_borrow_the_format_and_take_the_arguments() {
    let source = include_str!("../../../tests/pass/go-fmt.gown");
    let ir = emit_llvm(source).unwrap();
    for name in ["Sprint", "Sprintln", "Sprintf", "integer"] {
        assert!(ir.contains(&format!("@gown.fmt.{name}(")));
    }
    let library =
        "package main\nimport f \"fmt\"\nfunc main() { s := f.Sprintf(\"%b\", int64(-1 << 63)) }";
    check_with(
        library,
        Options {
            profile: Profile::Alloc,
            ..Default::default()
        },
    )
    .unwrap();
    let moved = include_str!("../../../tests/fail/fmt-moved.gown");
    let err = check(moved).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E204", 8));
    assert_eq!(emit_llvm(moved).unwrap_err(), err);
    for bad in ["true", "[]byte{1}...", "1, values..."] {
        let src = moved.replace("values...", bad);
        let e = check(&src).unwrap_err();
        assert_eq!((e.code, e.span.line), ("E102", 7));
        assert_eq!(emit_llvm(&src).unwrap_err(), e);
    }
}
