use gownc::{check, emit_llvm};

#[test]
fn split_inputs_remain_shared_and_output_is_owned() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/split-fn-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/split-fn-mut.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/split-fn-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/split-fn-state.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/split-fn-text.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/split-fn-token.gown"),
            8,
            "E204",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn all_four_operations_support_aliases_and_non_host_buffers() {
    use gownc::{check_with, Options, Profile};
    let src = r#"package main
import scan "bufio"
func main() {
    var bytes []byte
    a, raw, e := scan.ScanBytes(bytes, false)
    b, rune, f := scan.ScanRunes(bytes, false)
    c, line, g := scan.ScanLines(bytes, true)
    d, word, h := scan.ScanWords(bytes, true)
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    let ir = emit_llvm(src).unwrap();
    for method in ["ScanBytes", "ScanRunes", "ScanLines", "ScanWords"] {
        assert!(ir.contains(&format!("@gown.bufio.{method}(ptr")));
    }
    assert!(!ir.contains("@fopen("));
}

#[test]
fn token_can_be_changed_after_the_source_is_replaced() {
    let src = r#"package main
import "bufio"
func main() {
    data := []byte{65, 10}
    n, token, err := bufio.ScanLines(data, false)
    data = []byte{66}
    if n == 2 && err == nil { token[0] = data[0] }
}"#;
    check(src).unwrap();
    emit_llvm(src).unwrap();
}
