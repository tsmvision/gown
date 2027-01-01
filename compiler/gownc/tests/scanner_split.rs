use gownc::{check, emit_llvm};

#[test]
fn scanner_rejects_invalid_selectors_late_changes_and_live_loans() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/scanner-split-borrow.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-custom.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-int.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-late.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-loop.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-source.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/scanner-split-wrong.gown"),
            7,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn permit_fresh_loop_locals_and_mutually_exclusive_branches() {
    let src = r#"package main
import (stream "bufio"; "strings")
func example(flag bool) {
    for i := 0; i < 2; i++ {
        r := strings.NewReader("hello world")
        s := stream.NewScanner(&mut r)
        s.Split(stream.ScanWords)
        if flag { s.Scan() } else { s.Split(stream.ScanLines) }
        s.Scan()
    }
}
func main() { example(true) }"#;
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @gown.bufio.Scanner.Split("));
    let bad = src.replace("s.Scan() } else {", "s.Scan() }; if flag {");
    let d = check(&bad).unwrap_err();
    assert_eq!(d.code, "E205");
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);
}

#[test]
fn shadowing_cannot_forge_a_split_method_or_access_internal_selectors() {
    let src = r#"package main
import ("bufio"; "strings")
type Fake struct { ScanWords int }
func main() {
    r := strings.NewReader("text")
    s := bufio.NewScanner(&mut r)
    var bufio Fake
    s.Split(bufio.ScanWords)
}"#;
    let fake = src
        .replace("var bufio", "var fake")
        .replace("bufio.ScanWords", "fake.ScanWords");
    for (source, expected) in [(src, "E101"), (fake.as_str(), "E102")] {
        let d = check(source).unwrap_err();
        assert_eq!(d.code, expected);
        assert_eq!(emit_llvm(source).unwrap_err(), d);
    }
}
