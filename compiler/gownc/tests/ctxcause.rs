use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn custom_error_retains_its_identity_while_err_reports_standard_status() {
    let src = include_str!("../../../tests/pass/go-ctxcause.gown");
    for source in [
        src.to_owned(),
        src.replace("\"context\"", "c \"context\"")
            .replace("context.", "c."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        assert!(ir.contains("call void @gown.context.cancelCause("));
        assert!(ir.contains("call %error @gown.context.Cause("));
        assert!(ir.contains("call void @context.inherit("));
        assert!(ir.contains("call i1 @context.precedes("));
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                src,
                Options {
                    profile,
                    ..Options::default()
                }
            )
            .unwrap_err()
            .code,
            "E302"
        );
    }
}

#[test]
fn workers_can_copy_an_error_but_cannot_let_a_borrow_escape() {
    let src = r#"package main
import "context"
import "errors"
func cancel(stop context.CancelCauseFunc, cause error) { stop(cause) }
func main() {
    ctx, stop := context.WithCancelCause(context.TODO())
    reason := errors.New("stop")
    go cancel(stop, reason)
    <-ctx.Done()
    if errors.Is(context.Cause(ctx), reason) { println(1) }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @task.launch.cancel("));
    emit_llvm(include_str!("../../../tests/scheduler/ctxcause.gown")).unwrap();
    let invalid = include_str!("../../../tests/fail/ctxcause-ref.gown");
    assert_eq!(check(invalid).unwrap_err().code, "E207");
}

#[test]
fn initialized_cancel_replaces_the_unset_status() {
    let src = r#"package main
import "context"
func main() {
    var send context.CancelCauseFunc
    ctx, stop := context.WithCancelCause(context.Background())
    send = stop
    defer send(nil)
    ctx.Err()
}"#;
    emit_llvm(src).unwrap();
    let invalid = src.replace("send = stop", "send(nil)");
    let e = check(&invalid).unwrap_err();
    assert_eq!(e.code, "E210");
    assert_eq!(e, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn wrong_ctxcause_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ctxcause-empty.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-count.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-wrong.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-text.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-parent.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-timeout.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-missing.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-deadline.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-cause.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-extra.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-cancel.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-assign.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-defer.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-escaped.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-ref.gown"),
            10,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-go.gown"),
            8,
            "E303",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-zero.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-regular.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-deferzero.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/ctxcause-alias.gown"),
            10,
            "E210",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
