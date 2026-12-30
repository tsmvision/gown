use gownc::{check, emit_llvm, Diagnostic};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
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
