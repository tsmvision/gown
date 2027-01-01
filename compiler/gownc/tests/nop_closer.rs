use gownc::{check, emit_llvm};

#[test]
fn nop_keeps_one_exclusive_loan_and_forwards_only_supported_methods() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/nop-defer.gown"),
            10,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/nop-method.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/nop-missing.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/nop-move.gown"),
            10,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/nop-private.gown"),
            9,
            "E101",
        ),
        (include_str!("../../../tests/fail/nop-raw.gown"), 3, "E101"),
        (
            include_str!("../../../tests/fail/nop-read.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/nop-share.gown"),
            9,
            "E203",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn ioutil_works_without_an_io_import_and_close_never_closes_the_source() {
    let src = r#"package main
import old "io/ioutil"
import "strings"
func main() {
    file := strings.NewReader("a")
    wrapper := old.NopCloser(&mut file)
    wrapper.Close()
    wrapper.Close()
    file.Len()
}"#;
    let ir = emit_llvm(src).unwrap();
    let main = ir.split("define i32 @main()").nth(1).unwrap();
    assert_eq!(main.matches("call %error @gown.io.nop.Close").count(), 2);
    let close = ir
        .split("define internal %error @gown.io.nop.Close")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap();
    assert!(close.contains("ret %error zeroinitializer"));
    assert!(!close.contains("call "));
}

#[test]
fn an_incompatible_write_to_does_not_add_a_second_interface_slot() {
    let src = r#"package main
import "io"
type Input struct { Pos int }
func (r &mut Input) Read(dst &mut []byte) (int, error) { return 0, io.EOF }
func (r &mut Input) WriteTo(n int) int { return n }
func main() {
    var input Input
    r := io.NopCloser(&mut input)
    r.Close()
}"#;
    let ir = emit_llvm(src).unwrap();
    let main = ir.split("define i32 @main()").nth(1).unwrap();
    assert!(main.contains("call %io.nop @gown.io.NopCloser"));
    assert!(!main.contains("nopWithWriterTo"));
    assert!(check(include_str!("../../../tests/fail/nop-method.gown"))
        .unwrap_err()
        .message
        .contains("no WriteTo"));
    assert!(check(include_str!("../../../tests/fail/nop-missing.gown"))
        .unwrap_err()
        .message
        .contains("'io.Reader'"));
}
