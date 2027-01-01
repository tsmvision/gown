use gownc::{check, emit_llvm};

#[test]
fn buffered_output_rejects_invalid_owners_counts_and_close_order() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/bufw-borrow.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufw-byte.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/bufw-close.gown"),
            9,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/bufw-defer.gown"),
            7,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/bufw-late.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufw-method.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufw-move.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/bufw-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bufw-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bufw-size.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufw-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufw-string.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufw-target.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufw-zero.gown"),
            7,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn buffer_flush_precedes_the_borrowed_file_close_on_both_exits() {
    let src = include_str!("../../../tests/stdlib/buffered-file.gown");
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.matches("call %error @gown.bufio.Writer.Flush(").count(),
        2
    );
}

#[test]
fn adapters_retain_the_target_and_check_ordinary_method_names() {
    let src = r#"package main
import ("bytes"; "bufio"; "io"; "strings")
func main() {
    var dst bytes.Buffer
    w := bufio.NewWriter(&mut dst)
    r := strings.NewReader("abc")
    io.Copy(&mut w, &mut r)
    io.WriteString(&mut w, "end")
    other := bufio.NewWriter(&mut w)
    other.WriteByte(65)
    other.Flush()
    w.Flush()
    dst.Reset()
}"#;
    let ir = emit_llvm(src).unwrap();
    for op in ["WriteString", "ReadFrom"] {
        assert!(ir.contains(&format!("call {{ i64, %error }} @gown.bufio.Writer.{op}(")));
    }
    for action in ["dst.Reset()", "w.Flush()"] {
        let bad = src.replace(
            "other.WriteByte(65)",
            &format!("{action}; other.WriteByte(65)"),
        );
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, "E201");
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}
