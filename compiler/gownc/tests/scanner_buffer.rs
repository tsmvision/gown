use gownc::{check, emit_llvm};

#[test]
fn scanner_owns_its_buffer_and_rejects_late_configuration() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/scanner-buffer-borrow.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-branch.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-double.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-held.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-input.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-late.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-text.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/scanner-buffer-wrong.gown"),
            8,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn allow_replacing_the_buffer_before_a_scan_and_reusing_a_name() {
    let source = r#"package main
import (scan "bufio"; "strings")
func main() {
    r := strings.NewReader("a\nb\n")
    s := scan.NewScanner(&mut r)
    p := make([]byte, 0, 8)
    s.Buffer(p, 16)
    p = make([]byte, 0, 4)
    s.Buffer(p, 8)
    s.Split(scan.ScanLines)
    s.Scan()
}"#;
    check(source).unwrap();
    let ir = emit_llvm(source).unwrap();
    assert_eq!(
        ir.matches("call void @gown.bufio.Scanner.Buffer(").count(),
        2
    );
    assert!(ir.contains("call %buf @buf.slice(ptr %owner"));
}

#[test]
fn fresh_storage_each_iteration_and_no_late_setup_on_a_back_edge() {
    let source = r#"package main
import ("bufio"; "strings")
func main() {
    for i := 0; i < 3; i++ {
        r := strings.NewReader("text")
        s := bufio.NewScanner(&mut r)
        s.Buffer(make([]byte, 0, 4), 16)
        s.Scan()
    }
}"#;
    check(source).unwrap();
    let bad = source
        .replace("for i := 0; i < 3; i++ {", "")
        .replace("s.Buffer(", "for i := 0; i < 3; i++ { s.Buffer(");
    let d = check(&bad).unwrap_err();
    assert_eq!(d.code, "E205");
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);
}
