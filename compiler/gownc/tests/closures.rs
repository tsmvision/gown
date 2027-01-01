use gownc::{check, emit_llvm, Diagnostic};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn nested_workers_transfer_the_original_owner_and_report_escaping_loans() {
    let src = include_str!("../../../tests/pass/nested-capture.gown");
    let ir = emit_llvm(src).unwrap();
    for symbol in ["literal.0.main", "literal.1.literal.0.main"] {
        let call = format!("call void @task.launch.{symbol}(");
        assert_eq!(ir.matches(&call).count(), 1, "{call}");
    }
    let d = reject(
        include_str!("../../../tests/fail/nested-capture-borrow.gown"),
        "E207",
    );
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (6, 5, 8)
    );
    assert!(d.message.contains("'p'"));
    let d = reject(
        include_str!("../../../tests/fail/nested-capture-owner.gown"),
        "E204",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (10, 5));
    reject(include_str!("../../../tests/fail/escape.gown"), "E205");
}

#[test]
fn nested_workers_respect_local_bindings_and_each_transfer() {
    let src = r#"package main
func main() {
    data := []byte{10}
    go func() {
        data := []byte{20}
        go func() { println(data[0]) }()
    }()
    println(data[0])
}"#;
    emit_llvm(src).unwrap();
    let inner_use = src.replace("}()\n    }()", "}()\n        println(data[0])\n    }()");
    let d = reject(&inner_use, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (7, 6));
    let param = src.replace(
        "func() { println(data[0]) }()",
        "func(data int) { println(data) }(42)",
    );
    emit_llvm(&param).unwrap();
    let loan = src
        .replace("data := []byte{20}", "n := 42\n        r := &n")
        .replace("println(data[0]) }()", "println(*r) }()");
    let d = reject(&loan, "E207");
    assert_eq!((d.span.line, d.related[0].0.line), (7, 6));
    let grandchild = src.replace(
        "println(data[0]) }()",
        "go func() { println(data[0]) }() }()",
    );
    emit_llvm(&grandchild).unwrap();
}

#[test]
fn a_nested_worker_can_own_a_callback_argument_without_capturing_its_caller() {
    let src = r#"package main
func run(f func(int) int) int { return f(42) }
func main() {
    println(run(func(n int) int {
        go func() { println(n) }()
        return n
    }))
}"#;
    emit_llvm(src).unwrap();
    let nested = src.replace("println(n)", "println(run(func(i int) int { return i }))");
    reject(&nested, "E002");
    let escape = src
        .replace("println(run(func(n", "local := 42\n    println(run(func(n")
        .replace("println(n)", "println(local)");
    reject(&escape, "E101");
}

#[test]
fn unconditional_worker_defers_do_not_allocate_queue_entries() {
    let src = include_str!("../../../examples/closure.gown");
    assert!(!emit_llvm(src).unwrap().contains("call ptr @defer.push("));
    let nested = r#"package main
func main() {
    go func() {
        go func() { defer println(1) }()
        defer println(2)
    }()
}"#;
    let ir = emit_llvm(nested).unwrap();
    assert!(!ir.contains("call ptr @defer.push("));
    let conditional = nested.replace("defer println(1)", "if true { defer println(1) }");
    let ir = emit_llvm(&conditional).unwrap();
    assert_eq!(ir.matches("call ptr @defer.push(").count(), 1);
}

#[test]
fn nested_launch_depth_does_not_reset_the_block_limit() {
    let src = format!(
        "package main\nfunc main() {{ {}println(42){} }}",
        "go func() { ".repeat(41),
        " }()".repeat(41)
    );
    assert!(reject(&src, "E002").message.contains("nesting limit"));
}

#[test]
fn nested_defers_use_the_enclosing_worker_specialization() {
    let src = include_str!("../../../tests/pass/group-generic.gown");
    let ir = emit_llvm(src).unwrap();
    for kind in ["int", "uint32"] {
        let prefix = format!("define internal void @defer.entry.queued.literal.0.show.{kind}.");
        assert_eq!(ir.matches(&prefix).count(), 1);
    }
}

#[test]
fn captures_are_typed_packet_fields() {
    let source = include_str!("../../../examples/closure.gown");
    check(source).unwrap();
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("@task.launch.literal.0.main("));
    assert!(ir.contains("@task.launch.literal.1.main("));
    reject(&source.replace("}(40)", "}(true)"), "E102");
    reject(&source.replace("}()", "}"), "E002");
    let src = "package main\nfunc main() { data := []byte{1}; go func(){ data := 42; println(data) }(); println(data[0]) }";
    check(src).unwrap();
}

#[test]
fn workers_move_owners_but_cannot_keep_borrows() {
    let d = reject(
        include_str!("../../../tests/fail/capture-owner.gown"),
        "E204",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (8, 5));
    let d = reject(
        include_str!("../../../tests/fail/capture-borrow.gown"),
        "E207",
    );
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (6, 5, 7)
    );
    let src = include_str!("../../../tests/fail/writer-escape.gown").replace(
        "go io.WriteString(w, \"too late\")",
        "go func(){ io.WriteString(w, \"too late\") }()",
    );
    let d = reject(&src, "E207");
    assert!(d.message.contains("response writer"));
}

#[test]
fn captures_in_initializers_clauses_and_loop_bodies_are_lexical() {
    let source = r#"package main
func main() {
    names := []byte{1}
    n := 42
    out := make(chan int, 1)
    total := []byte{0}
    go func() {
        if m := n + 1; m > 0 {
            for i, v := range names { total[i] = v }
        }
        select { case out <- total[0]: default: }
    }()
    println(n)
}"#;
    check(source).unwrap();
    for name in ["total", "names"] {
        reject(
            &source.replace("println(n)", &format!("println({name}[0])")),
            "E204",
        );
    }
}

#[test]
fn joined_workers_propagate_uses_to_the_first_launch() {
    let src = include_str!("../../../tests/pass/joined-capture.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call void @task.launch.literal.").count(), 2);
    assert_eq!(
        ir.matches("call void @gown.sync.WaitGroup.Wait(").count(),
        2
    );
    for (wait, declaration) in [("outer.Wait()", 8), ("inner.Wait()", 10)] {
        let bad = src.replace(wait, &format!("{wait}; println(data[0])"));
        let d = reject(&bad, "E204");
        assert_eq!(d.related[0].0.line, declaration);
    }
    let nested = include_str!("../../../tests/fail/capture-interface.gown");
    let d = reject(nested, "E207");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (9, 7, 11)
    );
    assert!(d.message.contains("interface borrow"));
    let bound = include_str!("../../../tests/fail/capture-method.gown");
    let d = reject(bound, "E207");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (7, 6, 8)
    );
    assert!(d.message.contains("receiver"));
}

#[test]
fn group_launch_depth_is_bounded_like_go_launch_depth() {
    let src = format!(
        "package main\nimport \"sync\"\nfunc main() {{ var g sync.WaitGroup; {}println(42){} }}",
        "g.Go(func() { ".repeat(41),
        " })".repeat(41)
    );
    assert!(reject(&src, "E002").message.contains("nesting limit"));
}
