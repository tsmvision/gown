use gownc::{check, emit_llvm, Diagnostic};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn nested_calls_live_until_the_function_exits() {
    let src = include_str!("../../../tests/pass/defer-loop.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call ptr @defer.push("));
    assert!(ir.contains("call void @defer.drain("));
    assert!(!emit_llvm(include_str!("../../../examples/defer.gown"))
        .unwrap()
        .contains("@defer.push("));
    let d = reject(
        include_str!("../../../tests/fail/defer-nested.gown"),
        "E206",
    );
    assert_eq!(d.span.line, 8);
    reject(
        "package main\nfunc main(){var ch chan int; if true { defer close(ch) }}",
        "E208",
    );
    reject("package main\nfunc save(b []byte) {}\nfunc main() { b := []byte{1}; if true { defer save(b) }; println(b[0]) }", "E204");
}

#[test]
fn arguments_are_evaluated_once_results_and_retained_handles_are_released() {
    let src = include_str!("../../../examples/defer.gown");
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.mark(").count(), 3);
    assert_eq!(ir.matches("call %buf @gown.finish(").count(), 2);
    assert_eq!(ir.matches("call void @gown.context.cancel(").count(), 2);
    reject(&src.replace("defer cancel()", "defer cancel(1)"), "E102");
    reject(&src.replace("defer println(n)", "defer n"), "E206");
}

#[test]
fn deferred_arguments_hold_their_ownership_or_loan_until_return() {
    for (source, code) in [
        (include_str!("../../../tests/fail/defer-owner.gown"), "E204"),
        (include_str!("../../../tests/fail/defer-loan.gown"), "E201"),
    ] {
        let d = reject(source, code);
        assert_eq!((d.span.line, d.related[0].0.line), (8, 7));
    }
    let src = "package main\nfunc read(x &int) { println(*x) }\nfunc main() { x := 42; defer read(x); println(x) }";
    check(src).unwrap();
    reject(&src.replace("println(x)", "x++"), "E201");
    reject(
        "package main\nfunc main() { ch := make(chan int); defer close(ch); close(ch) }",
        "E208",
    );
}

#[test]
fn registrations_are_ordered_with_existing_cleanup_reservations() {
    let src = r#"package main
@drop(Finish)
type Job struct { Label string }
func (j &Job) Finish() error { return nil }
func inspect(j &Job) { println(j.Label) }
func main() {
    j := Job{Label: "ready"}
    defer j.Finish()
    defer inspect(j)
}"#;
    check(src).unwrap();
    reject(
        &src.replace(
            "defer j.Finish()\n    defer inspect(j)",
            "defer inspect(j)\n    defer j.Finish()",
        ),
        "E206",
    );
}

#[test]
fn cleanup_on_error_still_consumes_the_receiver() {
    let src = include_str!("../../../tests/fail/cleanup-twice.gown");
    let d = reject(src, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (14, 13));
    assert!(d.message.contains("'job' after cleanup"));
    assert!(d.related[0].1.contains("even on error"));
    let new = src.replace(
        "if err != nil { job.Close()",
        "if err != nil { job = Job{ID: 8}; job.Close()",
    );
    emit_llvm(&new).unwrap();
    let moved = src
        .replace("err := job.Close()", "other := job")
        .replace("if err != nil { job.Close() }", "job.Close()");
    assert!(reject(&moved, "E204").message.contains("moved struct"));
}

#[test]
fn deferred_borrows_must_run_before_cleanup() {
    let src = include_str!("../../../tests/fail/cleanup-after.gown");
    let d = reject(src, "E206");
    assert_eq!((d.span.line, d.related[0].0.line), (14, 13));
    assert!(d.help.unwrap().contains("register cleanup first"));
    let fixed = src.replace(
        "defer inspect(job)\n    defer job.Close()",
        "defer job.Close()\n    defer inspect(job)",
    );
    emit_llvm(&fixed).unwrap();
    let double = fixed.replace("defer inspect(job)", "defer job.Close()");
    let d = reject(&double, "E206");
    assert_eq!((d.span.line, d.related[0].0.line), (14, 13));
    let src = include_str!("../../../tests/pass/cleanup-order.gown");
    emit_llvm(src).unwrap();
}
