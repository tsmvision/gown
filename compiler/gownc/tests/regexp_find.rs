use gownc::{check, emit_llvm};

#[test]
fn find_results_can_outlive_the_callers_input_and_compiled_pattern() {
    let src = r#"package main
import rx "regexp"
func keep() (string, []byte, [][]int) {
    r, e := rx.Compile("ab?")
    data := []byte{97,98}
    s := "a"+"b"
    previous := r.FindString(s)
    r.Longest()
    first := r.Find(data)
    pairs := r.FindAllStringIndex(s, -1)
    return previous, first, pairs
}
func main() {
    s, first, pairs := keep()
    if len(s) != 2 || len(first) != 2 || len(pairs) != 1 { return }
}"#;
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @gown.regexp.addThread("));
    assert!(ir.contains("call %buf @gown.regexp.matches("));
}

#[test]
fn all_index_results_borrow_the_input_only_during_search() {
    let src = r#"package main
import "regexp"
func main() {
    r, e := regexp.Compile("ab?")
    data := []byte{97,98}
    result := r.FindAllIndex(data, 2)
    data[1] = 99
    r.Longest()
    for _, pair := range result { println(pair[1]) }
}"#;
    check(src).unwrap();
    assert!(emit_llvm(src).unwrap().contains(".FindAllIndex("));
}

#[test]
fn find_rejects_aliases_invalid_calls_and_duplicate_result_owners() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/refind-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-borrow.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/refind-count.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-data.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-duplicate.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/refind-index.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/refind-input.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/refind-internals.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/refind-limit.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-longest.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-method.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/refind-mode.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/refind-moved.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/refind-private.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/refind-readonly.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/refind-results.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/refind-shared.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/refind-state.gown"),
            5,
            "E101",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
