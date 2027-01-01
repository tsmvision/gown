use gownc::{check, emit_llvm};

#[test]
fn discard_rejects_mutable_global_access_and_normal_borrow_failures() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/discard-address.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/discard-assign.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/discard-hidden.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/discard-loan.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/discard-method.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/discard-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/discard-reader.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/discard-text.gown"),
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
fn aliases_work_without_an_explicit_io_import() {
    for pkg in ["io", "io/ioutil"] {
        let src = format!(
            r#"package main
import stream "{pkg}"
func main() {{
    data := []byte{{1, 2}}
    n, err := stream.Discard.Write(data)
    if err == nil {{ println(n) }}
}}"#
        );
        let ir = emit_llvm(&src).unwrap();
        let main = ir.split("define i32 @main()").nth(1).unwrap();
        assert!(main.contains("call { i64, %error } @gown.internal.discard.Write("));
        assert!(!ir.contains("@io.Discard ="));
    }
}

#[test]
fn multiple_discard_uses_do_not_introduce_a_shared_mutable_slot() {
    let src = r#"package main
import "io"
func write(a, b &mut io.Writer) {}
func main() { write(io.Discard, io.Discard) }
"#;
    let ir = emit_llvm(src).unwrap();
    let main = ir.split("define i32 @main()").nth(1).unwrap();
    assert_eq!(
        main.matches("store ptr @gown.internal.discard.Write,")
            .count(),
        2
    );
    let error = check(include_str!("../../../tests/fail/discard-method.gown")).unwrap_err();
    assert!(error.message.contains("io.Discard has no method 'Close'"));
}
