use gownc::{check, emit_llvm};

#[test]
fn a_single_return_call_forwards_all_results_in_order() {
    let source = r#"package main
func produce(x []byte) ([]byte, int) { return x, 42 }
func forward(x []byte) ([]byte, int) { return produce(x) }
func main() {
    x := []byte{1}
    data, n := forward(x)
    println(data[0]+n)
}"#;
    let ir = emit_llvm(source).unwrap();
    assert_eq!(ir.matches("call { %buf, i64 } @gown.produce(").count(), 1);
    for (replace, code, reason) in [
        (
            "([]byte, int, error)",
            "E103",
            "expected 3 return values, got 2",
        ),
        ("([]byte, bool)", "E103", "return value 2 requires 'bool'"),
        ("(int, int)", "E103", "return value 1 requires 'int'"),
    ] {
        let src = source.replace(
            "forward(x []byte) ([]byte, int)",
            &format!("forward(x []byte) {replace}"),
        );
        let d = bad_result(&src, code);
        assert!(d.message.contains(reason), "{d}");
    }
    bad_result(
        &source.replace("return produce(x)", "y:=x; return produce(x)"),
        "E204",
    );
    bad_result(
        &source.replace("return produce(x)", "return len(x)"),
        "E103",
    );
}

#[test]
fn results_keep_their_types_and_order() {
    let src = r#"package main
import "errors"
func read(n int) (int, uint32, bool, error) {
    if n < 0 { return n, 0, false, errors.New("invalid") }
    return n, 4294967295, true, nil
}
func main() {
    n, width, ok, err := read(1)
    if ok { println(n) }
    if err == nil { println(width) }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal { i64, i32, i64, %error } @gown.read"));
    assert!(ir.contains("extractvalue { i64, i32, i64, %error }"));
    assert!(ir.contains("icmp eq ptr"));
    for (old, new, code) in [
        ("return n, 0, false,", "return n, 0,", "E103"),
        ("return n, 0, false,", "return n, false, 0,", "E103"),
        ("n, width, ok, err :=", "n, width, ok :=", "E102"),
        ("n, width, ok, err :=", "n :=", "E102"),
        ("n, width, ok, err :=", "n, n, ok, err :=", "E101"),
        ("err == nil", "err == 0", "E102"),
        ("err == nil", "err > nil", "E102"),
        ("true, nil", "true, n", "E103"),
        (
            "int, uint32, bool, error",
            "int, []byte, bool, error",
            "E103",
        ),
    ] {
        let case = src.replace(old, new);
        let error = check(&case).expect_err(&case);
        assert_eq!(code, error.code, "{case}: {error}");
        assert_eq!(emit_llvm(&case).unwrap_err(), error);
    }
}

#[test]
fn returned_owners_move_once_and_discarded_results_are_freed() {
    let src = include_str!("../../../tests/pass/results.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal { %buf, %buf, %error } @gown.pair"));
    let bad = src
        .replace("[]int", "[]byte")
        .replace("return a, b, nil", "return a, a, nil");
    let err = check(&bad).unwrap_err();
    assert_eq!(err.code, "E204");
    assert_eq!(emit_llvm(&bad).unwrap_err(), err);
    let moved = src.replace("return a, b, nil", "left := a; return a, b, nil");
    assert_eq!(check(&moved).unwrap_err().code, "E204");
}

#[test]
fn json_uses_the_normal_borrow_checker() {
    let src = include_str!("../../../tests/fail/json-output.gown");
    let err = check(src).unwrap_err();
    assert_eq!((err.code, err.span.line, err.span.column), ("E102", 8, 23));
    assert!(err.message.contains("&mut n"));
    check(&src.replace("&n", "&mut n")).unwrap();
    let err = check(&src.replace(
        "json.Unmarshal(data, &n)",
        "r := &n; json.Unmarshal(data, &mut n); println(*r)",
    ))
    .unwrap_err();
    assert_eq!(err.code, "E201");
    let ir = emit_llvm(include_str!("../../../examples/json.gown")).unwrap();
    assert!(ir.contains("call %error @gown.json.Unmarshal("));
    assert!(!ir.contains("json.errors.New"));
}

fn bad_result(src: &str, code: &str) -> gownc::Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d, emit_llvm(src).unwrap_err());
    assert_eq!(d.code, code, "{src}: {d}");
    d
}

#[test]
fn named_result_slots_preserve_signature_and_transfer_owners() {
    let src = include_str!("../../../examples/named-results.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal { %buf, %error } @gown.packet"));
    assert!(ir.contains("define internal { i64, i64 } @gown.bounds()"));
    for definition in [
        "func f() (result [2]int) { result[1] = 42; return }",
        "func f() (x int, y, z uint32, ok bool) { x = -1; y = 4294967295; ok = true; return }",
        "func f() (x string, y []byte) { x = \"ok\"; y = []byte{42}; return }",
        "func f[T any](x T) (result T) { result = x; return }",
        "func f() (n int) { if n := 42; n > 0 { return n }; return }",
        "func f() (n int) { if n := 42; n > 0 { println(n) }; return }",
        "func f() (n int) { bump := &mut n; *bump++; return }",
        "func f() (x, y int) { x, y = 1, 2; return }",
        "func f() (string, map[string]string, error) { var m map[string]string; return \"ok\", m, nil }",
        "func f() (map[string]int, bool) { var m map[string]int; return m, true }",
        "func f() (x, y map[string]string) { return }",
        "type Pair struct { A int }\nfunc (p &Pair) f() (value int) { value = p.A; return }",
        "type A struct { N int }\ntype B struct { N int }\nfunc f() (A, B) {return A{}, B{}}",
        "func use(cb func(int) int) {}\nfunc f() { use(func(x int) (n int) { n = x; return }) }",
        "export \"C\" func f(x int) (n int) { n = x; return }",
    ] {
        let source = format!("package main\n{definition}\nfunc main() {{}}");
        emit_llvm(&source).unwrap_or_else(|e| panic!("{definition}: {e}"));
    }
}

#[test]
fn named_results_reject_ambiguous_bindings_and_missing_returns() {
    let d = bad_result(
        include_str!("../../../tests/fail/result-shadow.gown"),
        "E103",
    );
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (5, 3, 4)
    );
    let d = bad_result(
        include_str!("../../../tests/fail/result-duplicate.gown"),
        "E101",
    );
    assert_eq!((d.span.column, d.related[0].0.column), (21, 13));
    for (definition, code) in [
        ("func f() (a, a int) { return }", "E101"),
        ("func f() (x int, x string) { return }", "E101"),
        ("func f() (a int) { a := 42; return }", "E101"),
        ("func f() (a int) { a = 42 }", "E103"),
        ("func f() (a int, ok bool) { return 42 }", "E103"),
        ("func f() (a int, ok bool) { return false, 42 }", "E103"),
        ("func f() (a int, bool) { return }", "E002"),
        ("func f() (int, b bool) { return }", "E002"),
        ("func f() (view &[]int) { return }", "E205"),
        ("func f() (int, bool) { return }", "E103"),
        ("extern \"C\" { func f() (a int) }", "E301"),
    ] {
        let source = format!("package main\n{definition}\nfunc main() {{}}");
        bad_result(&source, code);
    }
}

#[test]
fn bare_returns_check_moves_on_each_path() {
    let src = include_str!("../../../tests/fail/result-moved.gown");
    let d = bad_result(src, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (8, 7));
    let src = src
        .replace("packet()", "packet(flag bool)")
        .replace("consume(data)", "if flag { consume(data) }");
    bad_result(&src, "E204");
    check(&src.replace("consume(data)", "consume(data); data = []byte{7}")).unwrap();
    check(&src.replace("consume(data)", "consume(data); return []byte{7}")).unwrap();
    let reserved = "package main\nimport \"os\"\nfunc f() (file os.File) { defer file.Close(); return }\nfunc main() {}";
    bad_result(reserved, "E206");
}

#[test]
fn blank_results_are_evaluated_once_and_do_not_bind_locals() {
    let src = include_str!("../../../examples/discard-results.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("@gown.produce(").count(), 2);
    assert_eq!(ir.matches("call { i64, i64 } @map.get(").count(), 2);
    let bad = include_str!("../../../tests/fail/discard-all.gown");
    let err = bad_result(bad, "E101");
    assert_eq!((err.span.line, err.span.column), (6, 2));
    assert!(err.help.unwrap().contains("call statement"));
    for (body, code) in [
        ("_, _ := m[\"k\"]", "E101"),
        ("_, n, n := triple()", "E101"),
        ("x := 1; x, _ := m[\"k\"]", "E101"),
        ("_, n := triple()", "E102"),
        ("_ := 4", "E002"),
        ("n, _ := m[\"k\"]; println(_)", "E002"),
        ("n := 1; n, _ = 2, 3", "E002"),
        ("_, n := m[\"k\"]; _++", "E002"),
        ("_, n := m[\"k\"]; if _ { return }", "E002"),
    ] {
        let source = format!("package main\nfunc triple() (int, int, int) {{ return 1, 2, 3 }}\nfunc main() {{ var m map[string]int; {body} }}");
        bad_result(&source, code);
    }
}

#[test]
fn discarding_other_results_never_restores_a_moved_input() {
    let src = r#"package main
func split(a []int) ([]int, int) { n := len(a); return a, n }
func main() {
    data := []int{1, 2}
    _, size := split(data)
    println(size)
}"#;
    check(src).unwrap();
    let invalid = src.replace("println(size)", "println(len(data))");
    let d = bad_result(&invalid, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (6, 5));
    let invalid = src
        .replace("_, size :=", "view := data[:]; _, size :=")
        .replace("println(size)", "println(len(view))");
    bad_result(&invalid, "E201");
}

#[test]
fn conditional_results_obey_scope_visibility_and_cleanup_rules() {
    let src = include_str!("../../../examples/if-results.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("@gown.pair(").count(), 2);
    let d = bad_result(
        include_str!("../../../tests/fail/if-result-scope.gown"),
        "E101",
    );
    assert_eq!((d.span.line, d.span.column), (8, 10));
    for (from, to, code) in [
        ("if n, ok", "if n, n", "E101"),
        ("if n, ok", "if _, _", "E101"),
        ("if n, ok", "if n, ok, other", "E102"),
        (
            "if n, ok := pair(n, ok); ok",
            "if n, ok := pair(n, ok); n",
            "E102",
        ),
        ("if value, found", "if m, found", "E101"),
        ("if at, found", "if values, found", "E101"),
        ("if at, found", "v := values[:]; if v, found", "E101"),
    ] {
        bad_result(&src.replace(from, to), code);
    }
    let named = r#"package main
func f() (n int) {
    var m map[string]int
    if n, ok := m["key"]; ok { return }
    return
}
func main() {}"#;
    let d = bad_result(named, "E103");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (4, 2, 4)
    );
    check(&named.replace("ok { return }", "ok { return n }")).unwrap();
    let moved = r#"package main
func take(a []int) (int, bool) { return len(a), true }
func main() {
    a := []int{1, 2}
    if x, ok := take(a); ok { println(x) }
    println(len(a))
}"#;
    let d = bad_result(moved, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (6, 5));
}
