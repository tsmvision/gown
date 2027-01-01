use gownc::{check, emit_llvm};

#[test]
fn reader_views_cannot_survive_an_advance() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/bview-advance.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bview-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bview-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bview-byte.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/bview-delim.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/bview-line.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bview-move.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bview-mutate.gown"),
            8,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/bview-repeat.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bview-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bview-slice.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bview-type.gown"),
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
fn reader_views_end_at_last_use_and_explicit_clones_survive() {
    let src = r#"package main
import ("bufio"; "strings"; "bytes")
func inspect(r &mut bufio.Reader) {
    if p, err := r.Peek(1); err == nil { println(len(p)) }
    part, _, _ := r.ReadLine()
    kept := bytes.Clone(part)
    r.ReadByte()
    println(len(kept))
}
func main() {
    src := strings.NewReader("a\nb")
    r := bufio.NewReader(&mut src)
    inspect(&mut r)
    src.ReadByte()
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.bufio.Reader.Peek("));
    assert!(ir.contains("@gown.bufio.Reader.ReadLine("));
    let bad = src.replace("len(kept)", "len(part)");
    let d = check(&bad).unwrap_err();
    assert_eq!(d.code, "E201");
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);
}

#[test]
fn forwarding_a_window_and_status_cannot_turn_views_into_owners() {
    let src = r#"package main
import "bufio"
func bad(r &mut bufio.Reader) ([]byte, error) {
    return r.Peek(1)
}
func main() {}"#;
    for op in ["Peek(1)", "ReadSlice(10)"] {
        let bad = src.replace("Peek(1)", op);
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, "E205");
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}
