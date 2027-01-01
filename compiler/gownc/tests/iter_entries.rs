use gownc::{check, emit_llvm};

#[test]
fn pull_checks_each_projection_and_retains_live_borrows() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/cursor-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cursor-chunk.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/cursor-delete.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/cursor-field.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cursor-map.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/cursor-pair.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cursor-sep.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/cursor-text.gown"),
            7,
            "E201",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn one_step_does_not_materialize_the_whole_sequence() {
    let src = include_str!("../../../tests/pass/go-iter-entries.gown");
    let ir = emit_llvm(src).unwrap();
    let body = ir
        .split("define internal %buf @gown.firstLine(")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert_eq!(body.matches("@gown.strings.nextLine(").count(), 1);
    assert_eq!(body.matches("@gown.strings.Clone(").count(), 2);
    assert!(!body.contains("@owners."));
    assert!(!body.contains("@gown.strings.Split("));
}

#[test]
fn an_owned_item_can_outlive_the_input_but_a_cursor_cannot_escape() {
    let pre = "package main\nimport (\"maps\"; \"iter\"; \"strings\"; \"bytes\")\n";
    let ok = "func pick(table &map[int]string) string { next, _ := iter.Pull(maps.Values(table)); v, _ := next(); return v }";
    emit_llvm(&format!("{pre}{ok}\nfunc main() {{}}")).unwrap();
    for (body, code) in [
        (
            "m := make(map[int][]byte); n, _ := iter.Pull(maps.Values(m))",
            "E102",
        ),
        (
            "s := \"a b\"; next, _ := iter.Pull(strings.FieldsSeq(s)); moved := s; next()",
            "E201",
        ),
        (
            "x := []byte{65}; next, _ := iter.Pull(bytes.Lines(x)); x[0] = 0; next()",
            "E201",
        ),
        (
            "next, _ := iter.Pull(strings.Lines(\"a\")); copy := next",
            "E205",
        ),
    ] {
        let src = format!("{pre}func main() {{ {body} }}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
