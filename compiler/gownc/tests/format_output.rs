use gownc::{check, emit_llvm};

#[test]
fn printed_arguments_and_output_transfers_are_checked_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/fmt-out-address.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-async.gown"),
            5,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-dest.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-spread.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-type.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fmt-out-writer.gown"),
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
fn alloc_supports_local_output_and_excludes_the_stdout_binding() {
    use gownc::{emit_llvm_with, Options, Profile};
    let options = Options {
        library: true,
        profile: Profile::Alloc,
        ..Options::default()
    };
    let src = r#"package main
import "fmt"
func Render(dst []byte, n int) []byte {
    dst = fmt.Appendf(dst, "%d", n)
    return fmt.Appendln(dst, "done", n > 0)
}
"#;
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("call %buf @gown.fmt.putBool("));
    assert!(!ir.contains("@printf("));
    assert!(!ir.contains("@gown.internal.writeStdout("));
    let bad = src.replace("dst = fmt.Appendf(dst, \"%d\", n)", "fmt.Println(n)");
    assert_eq!(emit_llvm_with(&bad, options).unwrap_err().code, "E101");
}

#[test]
fn stdout_has_a_fixed_format_and_evaluates_arguments_once() {
    let src = include_str!("../../../tests/pass/go-fmt-output.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.next(").count(), 2);
    assert_eq!(ir.matches("call %buf @gown.label(").count(), 1);
    assert!(ir.contains("@printf(ptr @.fmt.text, i32 %size, ptr %p)"));
    let simple = "package main\nimport \"fmt\"\nfunc main(){ fmt.Println(\"hello\", 1) }";
    let ir = emit_llvm(simple).unwrap();
    assert_eq!(ir.matches("declare i32 @printf(").count(), 1);
}
