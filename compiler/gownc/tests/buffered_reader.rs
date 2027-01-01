use gownc::{check, emit_llvm};

#[test]
fn buffered_input_preserves_the_reader_loan_and_mutable_destinations() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/bufr-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufr-borrow.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bufr-defer.gown"),
            7,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/bufr-move.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/bufr-nested.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufr-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bufr-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bufr-size.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufr-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bufr-text.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bufr-zero.gown"),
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
fn allow_typed_reader_loans_and_expose_only_public_methods() {
    let src = r#"package main
import (b "bufio"; "strings"; "io")
func consume(r &mut b.Reader) {
    dst := make([]byte, 1)
    io.ReadFull(r, &mut dst)
}
func main() {
    r := strings.NewReader("example")
    br := b.NewReader(&mut r)
    consume(&mut br)
    r.ReadByte()
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.bufio.Reader.Read("));
    assert!(ir.contains("@gown.bufio.readBlock("));
    for (old, new, expected) in [
        ("&mut b.Reader", "b.Reader", "E205"),
        ("consume(&mut br)", "consume(br)", "E203"),
        ("consume(&mut br)", "r.ReadByte(); consume(&mut br)", "E201"),
    ] {
        let bad = src.replace(old, new);
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, expected);
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}

#[test]
fn the_buffered_reader_does_not_require_file_access() {
    use gownc::{emit_llvm_with, Options, Profile};
    let src = r#"package main
import ("bufio"; "bytes")
func main() {
    p := []byte{0, 1}
    r := bytes.NewReader(p)
    b := bufio.NewReaderSize(&mut r, 1)
    b.ReadRune()
    b.UnreadByte()
    b.Discard(1)
}"#;
    let ir = emit_llvm_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(!ir.contains("@fopen("));
}
