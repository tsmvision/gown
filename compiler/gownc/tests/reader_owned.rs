use gownc::{check, emit_llvm};

#[test]
fn owned_reader_results_and_transfers_obey_borrows_and_moves() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/bowned-advance.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bowned-alias.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bowned-byte.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/bowned-copy.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bowned-delim.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bowned-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/bowned-negative.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/bowned-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bowned-read.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bowned-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bowned-view.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bowned-writer.gown"),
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
fn writer_to_dispatch_requires_a_checked_second_slot() {
    let src = r#"package main
import ("bufio"; "bytes"; "io")
type Source struct { N int }
func (s &mut Source) Read(p &mut []byte) (int, error) { return 0, io.EOF }
func (s &mut Source) WriteTo(dst &mut io.Writer) (int, error) { return 0, nil }
func main() {
    var s Source
    var dst bytes.Buffer
    r := bufio.NewReaderSize(&mut s, 16)
    io.Copy(&mut dst, &mut r)
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %bufio.reader @gown.internal.bufferDirectSize("));
    assert!(ir.contains("call { i64, %error } @gown.internal.bufferCopy("));
    for mismatch in ["WriteTo(dst int)", "Other(dst &mut io.Writer)"] {
        let fallback = emit_llvm(&src.replace("WriteTo(dst &mut io.Writer)", mismatch)).unwrap();
        // The default direct constructor calls its sized counterpart once.
        assert_eq!(
            fallback
                .matches("call %bufio.reader @gown.internal.bufferDirectSize(")
                .count(),
            1
        );
        assert_eq!(
            ir.matches("call %bufio.reader @gown.internal.bufferDirectSize(")
                .count(),
            2
        );
    }
}

#[test]
fn owned_bytes_and_text_can_leave_the_source_scope() {
    let src = r#"package main
import ("bufio"; "strings")
func first() (string, error) {
    src := strings.NewReader("left,right")
    r := bufio.NewReader(&mut src)
    return r.ReadString(44)
}
func main() {
    p, _ := first()
    println(len(p))
}"#;
    for code in [
        src.to_owned(),
        src.replace("ReadString", "ReadBytes")
            .replace("(string, error)", "([]byte, error)"),
    ] {
        let ir = emit_llvm(&code).unwrap();
        assert!(ir.contains("@gown.bufio.collectFragments("));
    }
}
