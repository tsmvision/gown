use gownc::{check, emit_llvm};

#[test]
fn iteration_and_filtering_keep_the_owner_borrowed() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/map-iter-alias.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/map-iter-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/map-iter-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/map-iter-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/map-iter-predicate.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/map-iter-shared.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/map-iter-types.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/slice-iter-back.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/slice-iter-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/slice-iter-write.gown"),
            7,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/slice-iter-zero.gown"),
            6,
            "E105",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn sequences_check_aliases_arity_and_element_types() {
    let pre = "package main\nimport (m \"maps\"; s \"slices\")\nfunc main() { var a map[string]int; var b map[int]int; var xs []int; ";
    for body in [
        "m.Collect(m.Keys(a))",
        "m.Insert(&mut b, m.Values(b))",
        "m.Insert(&mut b, m.All(a, b))",
        "m.Insert(&mut b, s.All(xs))",
        "m.DeleteFunc(&mut b, func(k &string, n int) bool { return true })",
        "for i := range m.Values(xs) {}",
        "for i := range s.All(b) {}",
        "for i, j := range s.Chunk(xs, 1) {}",
        "for i := range s.Backward(xs, 1) {}",
        "for i := range s.Chunk(xs, false) {}",
        "for i := range s.Chunk(b, 1) {}",
    ] {
        let src = format!("{pre}{body} }}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, "E102", "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
    for n in [-1, 0] {
        let src = format!("{pre}n := {n}; for range s.Chunk(xs, n) {{}} }}");
        assert_eq!(check(&src).unwrap_err().code, "E105");
    }
}

#[test]
fn range_evaluates_step_once_and_links_the_borrow_to_the_source() {
    let src = r#"package main
import "slices"
func width() int { return 2 }
func main() {
    a := []int{1,2,3}
    for group := range slices.Chunk(a, width()) {
        println(group[0])
    }
    a[0] = 1
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.width(").count(), 1);
    assert!(ir.contains("call %buf @gown.internal.chunkView("));
    let bad = src.replace("println(group[0])", "a[0] = 9; println(group[0])");
    assert_eq!(check(&bad).unwrap_err().code, "E201");
    emit_llvm(include_str!("../../../tests/pass/go-map-iterations.gown")).unwrap();
}
