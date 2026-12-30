use gownc::{check, emit_llvm};
fn program(body: &str) -> String {
    format!("package main\nfunc main() {{\n{body}\n}}\n")
}
fn rejects(body: &str, code: &str) {
    let s = program(body);
    let d = check(&s).unwrap_err();
    assert_eq!(d.code, code, "{body}: {d}");
    assert_eq!(emit_llvm(&s).unwrap_err().code, code);
}
#[test]
fn sequential_loans() {
    check(&program(
        "x := 3; a := &x; b := &x; println(*a + *b); r := &mut x; *r++; println(x)",
    ))
    .unwrap();
}
#[test]
fn conflict_spans() {
    let s = program("x := 1\nr := &x\nx++\nprintln(*r)");
    let e = check(&s).unwrap_err();
    assert_eq!((e.code, e.span.line, e.span.column), ("E201", 5, 1));
    assert!(e.message.contains("last used at line 6"));
}
#[test]
fn shared_cannot_mutate() {
    rejects("x := 3; a := &x; *a = 2", "E202");
}
#[test]
fn shared_writes_point_to_the_original_borrow() {
    for write in ["*r = 20", "*r++", "*r--"] {
        let source = program(&format!("a := 10\nr := &a\n{write}"));
        let error = check(&source).unwrap_err();
        assert_eq!((error.code, error.span.line), ("E202", 5));
        assert!(error.message.contains("r := &mut a"));
        assert!(error.message.contains("line 4"));
        assert_eq!(emit_llvm(&source).unwrap_err().message, error.message);
        check(&source.replace("r := &a", "r := &mut a")).unwrap();
    }
}
#[test]
fn shared_parameter_cannot_grant_write_access() {
    let source = "package main
func bump(n &mut int) { *n++ }
func forward(r &int) { bump(r) }
func main() {}";
    let error = check(source).unwrap_err();
    assert_eq!(error.code, "E203");
    assert!(error.message.contains("r &mut int"));
    assert_eq!(emit_llvm(source).unwrap_err().message, error.message);
    check(&source.replace("r &int", "r &mut int")).unwrap();
}
#[test]
fn mutable_calls_suggest_the_right_binding_or_argument() {
    for (arg, code, suggestion) in [
        ("a", "E203", "'&mut a'"),
        ("&a", "E102", "'&mut a'"),
        ("r", "E203", "'r := &mut a'"),
    ] {
        let source = format!(
            "package main
func bump(n &mut int) {{ *n++ }}
func main() {{ a := 10; r := &a; bump({arg}) }}"
        );
        let error = check(&source).unwrap_err();
        assert_eq!(error.code, code);
        assert!(error.message.contains(suggestion), "{}", error.message);
        assert_eq!(emit_llvm(&source).unwrap_err().message, error.message);
    }
}
#[test]
fn value_arguments_and_read_borrows_follow_the_signature() {
    let source = "package main
func byValue(n int) int { return n + 1 }
func read(n &int) int { return *n }
func main() {
    a := 10
    byValue(a)
    byValue(a + 1)
    read(a)
    read(&a)
    r := &a
    read(r)
    p := &mut a
    read(p)
    *p++
}";
    let ir = emit_llvm(source).unwrap();
    assert_eq!(ir.matches("call i64 @gown.byValue(i64 ").count(), 2);
    assert_eq!(ir.matches("call i64 @gown.read(ptr ").count(), 4);
}
#[test]
fn two_exclusive_loans() {
    rejects("x := 1; r := &mut x; t := &mut x; *r++; *t++", "E201");
}
#[test]
fn read_during_unique() {
    rejects("x := 1; r := &mut x; println(x); *r++", "E201");
}
#[test]
fn reject_overlapping_args() {
    for args in ["&mut x, &x", "&mut x, x", "p, p"] {
        let s=format!("package main\nfunc f(a &mut int, b &int) {{ *a = *b }}\nfunc main() {{ x := 1; p := &mut x; f({args}) }}");
        assert_eq!(check(&s).unwrap_err().code, "E201");
    }
}
#[test]
fn distinct_args() {
    check("package main\nfunc f(a &mut int, b &int) { *a = *b }\nfunc main() { x := 1; y := 2; f(&mut x, y) }").unwrap();
}
#[test]
fn mut_explicit() {
    for arg in ["x", "r"] {
        let s=format!("package main\nfunc f(a &mut int) {{ *a++ }}\nfunc main() {{ x := 1; r := &x; f({arg}) }}");
        assert_eq!(check(&s).unwrap_err().code, "E203");
    }
}
#[test]
fn missing_and_duplicate_names() {
    rejects("println(missing)", "E101");
    rejects("x := 1; x := 2", "E101");
    assert_eq!(check("package main\nfunc f() {}").unwrap_err().code, "E101");
}
#[test]
fn reject_unsupported_syntax() {
    rejects("return 1", "E103");
    rejects("println(1, 2)", "E102");
    rejects("x := 9999999999999999999999999", "E001");
    rejects("println(\"oops)", "E001");
    rejects("if x { y++ }", "E101");
    rejects("if { y++ }", "E002");
    rejects("x := 1; p := &x; y := p", "E102");
    rejects("x := 4; p := &x; q := &p", "E102");
    rejects("n := 0; *n++", "E102");
    rejects("println(1 / 0)", "E107");
    rejects("println(1 ^ 2)", "E001");
}
#[test]
fn return_and_calls() {
    let s = "package main\nfunc main() { println(a(1, 2)) }\nfunc a(x, y int) int { return x + y }";
    let ll = emit_llvm(s).unwrap();
    assert!(ll.contains("call i64 @gown.a(i64 1, i64 2)"));
    assert!(!ll.contains("malloc"));
    assert!(!ll.contains("noalias"));
    assert_eq!(
        check("package main\nfunc f() int {}\nfunc main() {}")
            .unwrap_err()
            .code,
        "E103"
    );
}
#[test]
fn text_is_escaped() {
    let ll = emit_llvm(&program(r#"println("안녕 %d \"Gown\"")"#)).unwrap();
    assert!(ll.contains("\\25\\64"));
    assert!(!ll.contains("안녕"));
}
#[test]
fn crlf_and_comments() {
    check("package main\r\n// ok\r\nfunc main() {\r\nx := 3 // comment\r\nprintln(x)\r\n}")
        .unwrap();
}
#[test]
fn limits() {
    rejects(
        &format!("println({}42{})", "(".repeat(90), ")".repeat(90)),
        "E002",
    );
}
