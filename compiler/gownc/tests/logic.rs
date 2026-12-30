use gownc::{check, emit_llvm, Diagnostic};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn logical_expressions_emit_branches_and_preserve_evaluation_order() {
    let ir = emit_llvm(include_str!("../../../examples/short-circuit.gown")).unwrap();
    assert_eq!(ir.matches("call i64 @gown.trace(").count(), 4);
    assert!(ir.contains("br i1 %cond"));
    let guarded = "package main\nfunc guard(x bool, n int) bool { return !x || n != 0 && 12 / n == 4 }\nfunc main() {}";
    let ir = emit_llvm(guarded).unwrap();
    assert!(!ir.contains("@calloc"));
    assert!(ir.find("br i1 %cond").unwrap() < ir.find("sdiv i64").unwrap());
    check("package main\nfunc test(a, b bool) bool { a, b = a || b, b && a; return a && !b }\nfunc main() {}").unwrap();
    check("package main\r\nfunc main() { x := true && // more\r\n    !false ||\r\n false }")
        .unwrap();
}

#[test]
fn constants_obey_precedence_and_every_operand_is_checked() {
    for (expr, result) in [
        ("true || false && false", 1),
        ("(true || false) && false", 0),
        ("!false && 3 > 1 + 1 || false", 1),
        ("false && false || !true || true == false", 0),
        ("2 == 3 && true || !false && 5 % 2 == 1", 1),
    ] {
        let src = format!("package main\nconst Flag = {expr}\nfunc get() bool {{ return Flag }}\nfunc main() {{}}");
        assert!(
            emit_llvm(&src)
                .unwrap()
                .contains(&format!("ret i64 {result}")),
            "{expr}"
        );
    }
    for (expr, code) in [
        ("true && 1", "E102"),
        ("1 || false", "E102"),
        ("true || missing", "E101"),
        ("false && 1 / 0 > 0", "E107"),
        ("false ||", "E002"),
        ("true & &false", "E002"),
        ("false | true", "E102"),
        ("true & false", "E102"),
    ] {
        reject(
            &format!("package main\nfunc main() {{ x := {expr} }}"),
            code,
        );
        reject(
            &format!("package main\nconst X = {expr}\nfunc main() {{}}"),
            code,
        );
    }
    for (op, logic) in [("|", "||"), ("&", "&&")] {
        for stmt in [
            format!("const X = false {op} true\nfunc main() {{}}"),
            format!("func main() {{ x := true {op} false }}"),
        ] {
            let d = reject(&format!("package main\n{stmt}"), "E102");
            assert!(d.help.as_deref().unwrap().contains(logic));
        }
    }
    let d = reject("package main\nfunc main() { x := true ||\n    1 }", "E102");
    assert_eq!((d.span.line, d.span.column), (3, 5));
    assert!(d.message.contains("bool"));
    reject("package main\nconst X = true || X\nfunc main() {}", "E101");
}

#[test]
fn live_loans_and_conditional_moves_survive_expression_joins() {
    let d = reject(include_str!("../../../tests/fail/short-move.gown"), "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (8, 7));
    let src = |body: &str| {
        format!(
            r#"package main
func consume(a []int) bool {{ return len(a) > 0 }}
func change(a &mut []int) bool {{ a[0]++; return true }}
func probe(flag bool) {{
    a := []int{{1}}
    {body}
}}
func main() {{}}"#
        )
    };
    for op in ["&&", "||"] {
        reject(
            &src(&format!(
                "v := a[:]; ok := flag {op} change(&mut a); println(v[0])"
            )),
            "E201",
        );
        reject(
            &src(&format!("ok := flag {op} consume(a); println(a[0])")),
            "E204",
        );
        reject(
            &src(&format!("for flag {op} consume(a) {{ println(1) }}")),
            "E204",
        );
        check(&src(&format!(
            "v := a[:]; ok := flag {op} v[0] > 0; a[0]++"
        )))
        .unwrap();
        check(&src(&format!(
            "ok := flag {op} consume(a); a = []int{{2}}; println(a[0])"
        )))
        .unwrap();
    }
    check(include_str!("../../../tests/pass/short-cleanup.gown")).unwrap();
}

#[test]
fn earlier_operands_retain_bounds_facts_across_conditional_arguments() {
    let src = |body: &str| {
        format!(
            r#"package main
func result(x bool) int {{ return 1 }}
func checkSize(data []byte, flag bool) {{
    {body}
}}
func main() {{}}"#
        )
    };
    for (body, code) in [
        (
            "i := 2; a := []int{1, 2}; a[i] = result(flag || flag)",
            "E104",
        ),
        ("a := []byte{0}; a[1 + 0] = result(flag && flag)", "E104"),
        ("data[len(data)] = result(flag || flag)", "E104"),
        (
            "a := make([]byte, len(data), result(flag || flag)); println(a[len(data)])",
            "E104",
        ),
        ("n := -1; a := make([]int, n, result(flag && flag))", "E105"),
    ] {
        reject(&src(body), code);
    }
    check(&src("a := []int{1}; i := 0; a[i] = result(flag || flag)")).unwrap();
}

#[test]
fn logical_chains_are_flat_and_bounded() {
    for op in [" && ", " || "] {
        let source = |n| {
            format!(
                "package main\nfunc main() {{ x := {} }}",
                vec!["true"; n].join(op)
            )
        };
        check(&source(129)).unwrap();
        reject(&source(130), "E002");
    }
}
