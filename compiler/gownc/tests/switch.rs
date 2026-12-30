use gownc::{check, emit_llvm, Diagnostic};

fn program(body: &str) -> String {
    format!("package main\nfunc main() {{ {body} }}")
}

fn reject(source: &str, code: &str) -> Diagnostic {
    let d = check(source).expect_err(source);
    assert_eq!(d.code, code, "{source}: {d}");
    assert_eq!(emit_llvm(source).unwrap_err(), d);
    d
}

#[test]
fn evaluates_a_single_tag_and_uses_ordered_branches() {
    let ir = emit_llvm(include_str!("../../../examples/switch.gown")).unwrap();
    assert_eq!(ir.matches("call i64 @gown.mark(").count(), 6);
    assert!(ir.contains("icmp eq i32"));
    assert!(!ir.contains("@calloc"));
    for body in [
        "switch {}",
        "switch { default: }",
        "switch true { case false: case true: }",
        "x := 3; switch x { case x, x: case 3: }",
        "x := 3; switch x := x+1; { case x > 3: println(x) }; println(x)",
        "x := 3; switch x > 0 { case x > 1 && x != 2, x == 0: x++ }",
        "var m map[string]int; m[\"a\"] = 1; switch n,ok := m[\"a\"]; ok { case true: println(n) }",
        "switch 1 { case 1: n := 1; println(n); default: n := 2; println(n) }",
        "a := [2]int{1,2}; for _,v := range a { switch v { case 1: continue; default: break }; break }",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    emit_llvm(
        "package main
func pick[T any](x, y T) T {
    switch x { case y: var same T = x; return same; default: var empty T; return empty }
}
func main() { println(pick(1,2)); ok := pick(true,false) }",
    )
    .unwrap();
}

#[test]
fn syntax_and_case_diagnostics_mark_the_offending_tokens() {
    for (source, code, line, col, previous) in [
        (
            include_str!("../../../tests/fail/switch-default.gown"),
            "E002",
            7,
            2,
            5,
        ),
        (
            include_str!("../../../tests/fail/switch-case.gown"),
            "E102",
            9,
            10,
            7,
        ),
    ] {
        let d = reject(source, code);
        assert_eq!(
            (d.span.line, d.span.column, d.related[0].0.line),
            (line, col, previous)
        );
        assert!(d.help.is_some());
    }
    for body in [
        "switch { case : }",
        "switch { case true, : }",
        "switch { case true println(0) }",
        "switch 1 { println(0) }",
        "switch n := 1 { case 1: }",
        "switch { case true: fallthrough; default: }",
        "switch { case true: return default: }",
        "switch { case true: return;",
        "case 1: println(1)",
        "default: println(1)",
    ] {
        reject(&program(body), "E002");
    }
    let nested = format!("{}{}", "switch { default: ".repeat(41), "}".repeat(41));
    assert!(reject(&program(&nested), "E002")
        .message
        .contains("nesting"));
}

#[test]
fn scalar_cases_match_the_tag_and_constant_values_must_be_unique() {
    for body in [
        "switch \"abc\" { default: }",
        "switch []int{1} { default: }",
        "switch { case 1: }",
        "switch 1 { case true: }",
        "switch 1 { case 1, 1: }",
        "switch { case 1 > 0: case !false: }",
        "var k uint32; switch k { case 2: case uint32(2): }",
        "var k uint32; switch k { case -1: }",
        "var n int; switch n = 3; n { default: }",
    ] {
        reject(&program(body), "E102");
    }
    for body in [
        "switch i := 1; i { default: }; println(i)",
        "switch { case true: k := 1; case false: println(k) }",
        "a := []int{1}; switch a := 1; a { default: }",
        "switch { case true: case missing: }",
    ] {
        reject(&program(body), "E101");
    }
}

#[test]
fn exits_target_the_innermost_applicable_scope() {
    for body in [
        "switch { default: continue }",
        "break",
        "continue",
        "switch { default: break; println(1) }",
        "switch { case false: return; default: return }; println(1)",
    ] {
        reject(&program(body), "E103");
    }
    let d = reject(
        include_str!("../../../tests/fail/switch-return.gown"),
        "E103",
    );
    assert_eq!((d.span.line, d.span.column), (3, 6));
    let func = |body: &str| {
        format!("package main\nfunc f(x int) int {{ switch x {{ {body} }} }}\nfunc main() {{}}")
    };
    reject(&func("case 1: return 1"), "E103");
    reject(
        &func("case 1: if x>0 { break }; return 1; default: return 2"),
        "E103",
    );
    emit_llvm(&func(
        "case 1: switch x { default: break }; return 1; default: return 0",
    ))
    .unwrap();
    emit_llvm(&func("case 1: for { break }; return 1; default: return 0")).unwrap();
    emit_llvm(include_str!("../../../tests/pass/switch-cleanup.gown")).unwrap();
}

#[test]
fn ownership_and_bounds_are_checked_on_dispatch_edges_and_at_joins() {
    let d = reject(include_str!("../../../tests/fail/switch-move.gown"), "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (11, 8));
    let src = |body: &str| {
        format!(
            "package main
func consume(a []int) int {{ return len(a) }}
func test(n int) {{ a := []int{{1}}; {body} }}
func main() {{}}"
        )
    };
    reject(
        &src("switch n { case 1: consume(a); break; default: }; println(a[0])"),
        "E204",
    );
    reject(&src("switch n { case consume(a): case a[0]: }"), "E204");
    reject(
        &src("v := a[:]; switch n { case 1: a[0] = 2 }; println(v[0])"),
        "E201",
    );
    reject(
        &src("switch n { case 1: a = []int{3}; default: a = []int{2} }; println(a[1])"),
        "E104",
    );
    emit_llvm(&src(
        "switch n { case 1: consume(a); return; default: }; println(a[0])",
    ))
    .unwrap();
    emit_llvm(&src(
        "switch n { case 1: v := a[:]; println(v[0]); default: a[0] = 2 }; a[0] = 3",
    ))
    .unwrap();
}
