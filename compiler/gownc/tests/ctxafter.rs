use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn registering_an_inert_context_does_not_start_a_waiter() {
    let src = include_str!("../../../tests/pass/go-ctxafter.gown");
    for source in [
        src.to_owned(),
        src.replace("\"context\"", "c \"context\"")
            .replace("context.", "c."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        let body = ir
            .split_once("define internal void @after.schedule(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(body.contains("br i1 %nil, label %done, label %submit"));
        assert!(ir.contains("call i64 @gown.context.stopAfter("));
        assert!(ir.contains("call i1 @after.pending("));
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
fn one_shot_workers_take_ownership_only_on_dispatch() {
    let src = include_str!("../../../tests/scheduler/ctxafter.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("%fired = icmp eq i64 %status, 9"));
    assert!(ir.contains("br i1 %fired, label %done, label %release"));
    let invalid = include_str!("../../../tests/fail/afterfunc-owner.gown");
    assert_eq!(check(invalid).unwrap_err().code, "E207");
    assert_eq!(check(invalid).unwrap_err(), emit_llvm(invalid).unwrap_err());
    emit_llvm(include_str!("../../../tests/stdlib/ctxafter.gown")).unwrap();
}

#[test]
fn the_same_callback_can_be_registered_on_a_timer_and_a_context() {
    let src = r#"package main
import "time"
import "context"
func never() {}
func main() {
    root := context.Background()
    first := context.AfterFunc(root, never)
    defer first()
    second := time.AfterFunc(time.Hour, never)
    second.Stop()
    go func() { first() }()
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.matches("define internal ptr @after.new.never(").count(),
        1
    );
    assert_eq!(ir.matches("call ptr @after.new.never(").count(), 2);
    let plain = emit_llvm(include_str!("../../../tests/pass/go-ctxcause.gown")).unwrap();
    assert!(!plain.contains("@after.wait("));
}

#[test]
fn wrong_ctxafter_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ctxafter-missing.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-arg.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-value.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-unknown.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-defer.gown"),
            7,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-go.gown"),
            7,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-stop.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-flag.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-double.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-lost.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-borrow.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-loan.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-send.gown"),
            8,
            "E303",
        ),
        (
            include_str!("../../../tests/fail/ctxafter-cancel.gown"),
            7,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
