use gownc::{check, check_with, emit_llvm, emit_llvm_with, Diagnostic, Options, Profile};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

fn program(body: &str) -> String {
    format!("package main\nfunc main() {{ {body} }}")
}

#[test]
fn a_case_requires_one_communication_and_there_is_one_default() {
    let d = reject(
        include_str!("../../../tests/fail/select-default.gown"),
        "E002",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (6, 5));
    for case in ["1", "v := 4", "x++", "v, ok, x := <-ch", "ch <-", "<-"] {
        reject(
            &program(&format!("var ch chan int; select {{case {case}:}}")),
            "E002",
        );
    }
    for body in [
        "var ch <-chan int; select {case ch <- 1:}",
        "var ch chan<- int; select {case <-ch:}",
        "var ch chan bool; select {case ch <- 1:}",
        "var ch chan int; var v bool; select {case v = <-ch:}",
    ] {
        reject(&program(body), "E102");
    }
    reject(
        &program("var ch chan int; select {case v := <-ch: println(v)}; println(v)"),
        "E101",
    );
}

#[test]
fn only_a_guaranteed_closed_send_fails_before_selection() {
    let d = reject(
        include_str!("../../../tests/fail/select-closed.gown"),
        "E208",
    );
    assert_eq!((d.span.line, d.span.column), (10, 11));
    assert_eq!(d.related[0].0.line, 6);
    check(&program(
        "ch := make(chan int); close(ch); select {case ch <- 42: case <-ch:}",
    ))
    .unwrap();
    check(&program(
        "var ch chan int; select {case ch <- 42: default:}",
    ))
    .unwrap();
}

#[test]
fn a_send_commits_only_the_selected_owner() {
    let d = reject(
        include_str!("../../../tests/fail/select-moved.gown"),
        "E204",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (11, 7));
    check(&program("var ch chan []byte; b := []byte{1}; select {case ch <- b: return; default: println(len(b))}; println(b[0])")).unwrap();
    check(&program("var ch chan []byte; b := []byte{1}; select {case ch <- b: b = []byte{2}; default:}; println(b[0])")).unwrap();
    reject(
        &program("var ch chan []byte; b := []byte{1}; select {case ch <- b: println(b[0])}"),
        "E204",
    );
    let change = "package main\nfunc edit(b &mut []byte) []byte { b[0] = 2; return []byte{1} }\nfunc main(){ var ch chan []byte; b := []byte{1}; select {case ch <- b: case ch <- edit(&mut b):} }";
    reject(change, "E201");
    let build = "package main\nfunc build(b []byte) []byte {return b}\nfunc main(){var ch chan []byte; b := []byte{1}; select{case ch <- build(b): default: println(b[0])}}";
    reject(build, "E204");
}

#[test]
fn select_uses_the_optional_runtime_and_a_scope_per_clause() {
    for src in [
        include_str!("../../../examples/select.gown"),
        include_str!("../../../tests/pass/select-workers.gown"),
        include_str!("../../../tests/pass/select-owners.gown"),
        include_str!("../../../tests/pass/select-evaluation.gown"),
    ] {
        check(src).unwrap();
        let ir = emit_llvm(src).unwrap();
        assert!(ir.contains("@choice.run("));
        assert!(ir.contains("@choice.unlink("));
    }
    assert!(!emit_llvm(include_str!("../../../examples/worker.gown"))
        .unwrap()
        .contains("@choice."));
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        let src = program("select { default: }");
        let d = check_with(&src, opts).unwrap_err();
        assert_eq!(d.code, "E302");
        assert_eq!(emit_llvm_with(&src, opts).unwrap_err(), d);
    }
    check(&program("select {}")).unwrap();
    check(&program("select { default: break }; println(1)")).unwrap();
    reject(&program("select {}; println(1)"), "E103");
}

#[test]
fn all_operands_are_checked_even_when_a_case_cannot_win() {
    let source = include_str!("../../../tests/pass/select-evaluation.gown");
    let ir = emit_llvm(source).unwrap();
    assert_eq!(ir.matches("call %buf @gown.value(").count(), 2);
    let borrowed = "package main
func publish(data &[]byte) {
    var disabled chan []byte
    select {
    case disabled <- *data:
    default:
    }
}
func main() {}";
    let d = reject(borrowed, "E205");
    assert_eq!((d.span.line, d.related[0].0.line), (5, 2));
    let bad = include_str!("../../../tests/fail/select-moved.gown");
    reject(bad, "E204");
    let protected = bad.replace("case jobs <- data:", "case jobs <- data: return");
    emit_llvm(&protected).unwrap();
}
