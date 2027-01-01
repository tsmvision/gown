use gownc::{check, emit_llvm};

#[test]
fn consumers_check_moves_types_and_result_sizes() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/seq-bound.gown"),
            7,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/seq-callback.gown"),
            6,
            "E102",
        ),
        (include_str!("../../../tests/fail/seq-keys.gown"), 7, "E204"),
        (
            include_str!("../../../tests/fail/seq-moved.gown"),
            8,
            "E204",
        ),
        (include_str!("../../../tests/fail/seq-pair.gown"), 6, "E102"),
        (include_str!("../../../tests/fail/seq-self.gown"), 6, "E204"),
        (
            include_str!("../../../tests/fail/seq-text-loan.gown"),
            7,
            "E201",
        ),
        (include_str!("../../../tests/fail/seq-type.gown"), 7, "E102"),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), err);
    }
}

#[test]
fn single_value_sequences_keep_type_and_source_provenance() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-slice-consumers.gown")).unwrap();
    assert!(ir.contains("call void @gown.slices.sortBytes("));
    assert!(ir.contains("call void @gown.slices.sortText("));
    let pre = "package main\nimport (m \"maps\"; s \"slices\")\nfunc main() { var a map[string]int; var b []byte; var x []int; ";
    for (body, code) in [
        ("s.Collect(x)", "E102"),
        ("s.Sorted(m.All(a))", "E102"),
        ("s.Sorted(s.Chunk(x, 1))", "E102"),
        ("s.AppendSeq(x)", "E102"),
        (
            "s.SortedFunc(s.Values(b), func(x, y int) int { return x-y })",
            "E102",
        ),
        ("s.sortText(m.Keys(a))", "E101"),
        ("s.Sort(b)", "E203"),
        ("vals := s.Collect(s.Values(b)); println(vals[0])", "E104"),
        (
            "a[\"a\"] = 2; vals := s.Collect(m.Values(a)); println(vals[1])",
            "E104",
        ),
    ] {
        let src = format!("{pre}{body} }}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}

#[test]
fn forwarded_comparator_and_nonempty_inputs_evaluate_once() {
    let src = r#"package main
import "slices"
func once(a &[]int) &[]int { return a[1:] }
func by(a &[]int, cmp func(int, int) int) []int {
    return slices.SortedFunc(slices.Values(once(a)), cmp)
}
func main() {
    x := []int{4, 2, 3}
    y := by(x, func(a, b int) int { return a-b })
    x[1] = 7
    println(y[0])
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call %buf @gown.once(").count(), 1);
}
