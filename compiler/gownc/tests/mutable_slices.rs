use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        "package main
func read(x &[]int) int {{ return len(x) }}
func fill(x &mut []int) {{ x[0]++ }}
func both(x, y &mut []int) {{}}
func take(x []int) {{}}
func update(x &mut []int) &[]int {{ x[0]++; return x[:] }}
func main() {{
    a := make([]int, 4, 8)
    {body}
}}"
    )
}

fn reject(body: &str, code: &str) {
    let s = program(body);
    let e = check(&s).expect_err(body);
    assert_eq!(e.code, code, "{body}: {e}");
    assert_eq!(e.span.line, 9);
    assert_eq!(e.to_string(), emit_llvm(&s).unwrap_err().to_string());
}

#[test]
fn partial_writes_use_the_original_allocation_and_end_at_last_use() {
    check(include_str!("../../../examples/mutable-slices.gown")).unwrap();
    for body in [
        "v := &mut a[:]; v[2] = 7; println(a[2])",
        "p := &mut a; v := &mut p[1:3]; v[0]++; p[0]++; a[0]++",
        "v := &mut a[1:]; w := &mut v[:2]; fill(w); v[1]++; take(a)",
        "v := &mut a[1:3]; x := v[:]; read(x); v[0]++; take(a)",
        "v := &mut a[1:2]; for i := range v { println(i) }; v[0]++",
        "b := []int{1}; both(&mut a[1:], &mut b[:])",
        "v := update(&mut a[1:]); println(v[0]); a[1]++",
        "v := &mut a[1:]; if true { v[0]++ } else { take(a) }",
        "v := &mut a[4:4]; n := len(v); a = append(a, n)",
        "for i := 0; i < 4; i++ { fill(&mut a[i:i+1]) }",
        "fill(&mut a[:2]); fill(&mut a[2:]); println(len(a))",
    ] {
        let ir = emit_llvm(&program(body)).unwrap();
        if body.contains("[1:") {
            assert!(ir.contains("call %buf @buf.slice("));
        }
    }
}

#[test]
fn writable_views_exclude_other_live_accesses_to_the_owner() {
    for body in [
        "v := &mut a[1:]; a[0]++; v[0]++",
        "v := &mut a[1:3]; read(a); fill(v)",
        "v := &mut a[1:]; p := &a[2]; println(*p); v[0]++",
        "v := &mut a[1:]; a = append(a, 3); v[0]++",
        "v := &mut a[1:]; take(a); println(len(v))",
        "v := a[:1]; fill(&mut a[2:]); println(len(v))",
        "p := &mut a; v := &mut p[1:]; p[2]++; v[1]++",
        "v := &mut a[1:]; w := v[:]; v[0]++; read(w)",
        "both(&mut a[:2], &mut a[1:])",
        "both(&mut a[:2], &mut a[2:])",
        "copy(&mut a[1:], a[:1])",
        "v := update(&mut a[1:]); a[2]++; println(len(v))",
        "for range a { fill(&mut a[1:]) }",
    ] {
        reject(body, "E201");
    }
    let e = check(include_str!("../../../tests/fail/mutable-conflict.gown")).unwrap_err();
    assert_eq!((e.span.line, e.related[0].0.line), (6, 5));
    assert!(e.message.contains("exclusive borrow"));
}

#[test]
fn writable_views_cannot_upgrade_shared_permissions_or_move_storage() {
    for (body, code) in [
        ("r := &a; fill(&mut r[:])", "E203"),
        ("v := a[:]; p := &mut v[1:2]", "E203"),
        ("v := update(&mut a[1:]); fill(&mut v[:])", "E203"),
        ("read(&mut a[1:])", "E102"),
        ("fill(a[1:])", "E102"),
        ("var b []byte; fill(&mut b[:])", "E102"),
        ("v := &mut a[1:]; *v = []int{1}", "E102"),
        ("v := &mut a[1:]; take(*v)", "E205"),
        ("v := &mut a[1:]; b := append(v, 3)", "E205"),
        ("take(a); fill(&mut a[:])", "E204"),
        ("take(&mut a[1:2])", "E205"),
    ] {
        reject(body, code);
    }
    let e = check(include_str!("../../../tests/fail/mutable-slice.gown")).unwrap_err();
    assert_eq!(e.code, "E203");
    assert_eq!((e.span.line, e.related[0].0.line), (6, 5));
    let bad = "package main\nfunc bad() &[]int { a := []int{1}; v := &mut a[:]; return v }\nfunc main() {}";
    assert_eq!(check(bad).unwrap_err().code, "E205");
    assert_eq!(emit_llvm(bad).unwrap_err().code, "E205");
}

#[test]
fn subrange_writes_keep_source_and_view_bounds_distinct() {
    for body in [
        "fill(&mut a[:5])",
        "v := &mut a[1:3]; v[2]++",
        "v := &mut a[1:3]; v[1]++; println(a[4])",
        "v := &mut a[1:3]; fill(v); println(v[2])",
        "v := &mut a[1:3]; v[0]++; println(v[2])",
        "v := &mut a[1:3]; w := &mut v[1:3]",
        "fill(&mut a[1:3]); println(a[4])",
        "v := update(&mut a[1:3]); println(v[2])",
        "v := &mut a[2:2]; v[0] = 3",
    ] {
        reject(body, "E104");
    }
}
