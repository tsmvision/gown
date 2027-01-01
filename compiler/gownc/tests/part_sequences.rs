use gownc::{check, emit_llvm};

#[test]
fn part_borrows_and_failed_output_agree() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/part-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/part-collect.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/part-escape.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/part-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/part-predicate.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/part-separator.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/part-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/part-type.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/part-write.gown"),
            7,
            "E202",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn scan_one_part_at_a_time_without_eager_split_or_clone() {
    let src = r#"package main
import ("strings"; "bytes")
func source() string { return "one,two" }
func split() string { return "," }
func main() {
    for field := range strings.SplitSeq(source(), split()) {
        println(field)
        break
    }
    b := []byte{1,10,2,10}
    for line := range bytes.Lines(b[:]) { println(line[0]) }
    b[0] = 8
}"#;
    let ir = emit_llvm(src).unwrap();
    let main = ir
        .split("define i32 @main()")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    for name in ["source", "split", "strings.nextSplit", "bytes.nextLine"] {
        assert_eq!(main.matches(&format!("@gown.{name}(")).count(), 1);
    }
    assert!(!main.contains("gown.strings.Split("));
    assert!(!main.contains("gown.bytes.Clone("));
    assert!(!main.contains("@owners."));
    assert!(main.contains("@gown.internal.chunkView("));
    emit_llvm(include_str!("../../../tests/pass/go-part-sequences.gown")).unwrap();
}

#[test]
fn part_sequence_cannot_escape_its_input_or_hide_wrong_arity() {
    let pre = "package main\nimport (\"strings\"; \"bytes\"; \"slices\")\n";
    for (body, code) in [
        ("func bad() &string { for line := range strings.Lines(strings.Clone(\"a\")) { return line }; return \"b\" }", "E205"),
        ("func bad() { var a []byte; for range bytes.Lines(a, a) {} }", "E102"),
        ("func bad() { for range strings.SplitSeq(\"text\") {} }", "E102"),
        ("func bad() { var x []int; for range bytes.FieldsSeq(x) {} }", "E102"),
        ("func bad() { var x []byte; slices.AppendSeq(x, strings.FieldsSeq(\"a\")) }", "E102"),
        ("func bad() { var x []byte; bytes.nextLine(x, 0) }", "E101"),
    ] {
        let src = format!("{pre}{body}\nfunc main() {{}}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
