use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn worker_tickets_are_distinct_from_manual_completion() {
    let source = include_str!("../../../tests/pass/go-waitcount.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "join \"sync\"")
            .replace("sync.", "join."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        for symbol in [
            "call ptr @gown.sync.share(",
            "call void @gown.sync.WaitGroup.Done(",
            "call void @group.finish(",
            "call void @group.release(",
        ] {
            assert!(ir.contains(symbol), "{symbol}");
        }
        assert!(!ir.contains("call void @group.finish(ptr null)"));
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                source,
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
fn changes_through_helpers_or_other_tasks_prevent_stale_diagnostics() {
    let src = r#"package main
import "sync"
func start(g &mut sync.WaitGroup) { g.Add(1) }
func main() {
    var g sync.WaitGroup
    start(&mut g)
    g.Done()
    g.Wait()
    ready := make(chan int)
    go func() {
        g.Add(1)
        ready <- 1
    }()
    <-ready
    g.Done()
    g.Wait()
}"#;
    emit_llvm(src).unwrap();
}

#[test]
fn only_proven_counter_failures_reject_a_program() {
    let src = r#"package main
import "sync"
func choose(flag bool) {
    var g sync.WaitGroup
    if flag { g.Add(1) } else { g.Add(2) }
    g.Done()
    g.Wait()
}
func main() { choose(true) }"#;
    emit_llvm(src).unwrap();
    let invalid = src
        .replace("g.Add(2)", "g.Add(1)")
        .replace("g.Done()", "g.Add(-2)");
    let e = check(&invalid).unwrap_err();
    assert_eq!(e.code, "E104");
    assert!(e.message.contains("from 1 to -1"));
    assert_eq!(e, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn wrong_waitcount_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/waitcount-zero.gown"),
            7,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/waitcount-negative.gown"),
            7,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/waitcount-underflow.gown"),
            9,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/waitcount-overflow.gown"),
            8,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/waitcount-delta.gown"),
            7,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/waitcount-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/waitcount-argument.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/waitcount-done.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/waitcount-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/waitcount-borrow.gown"),
            10,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/waitcount-read.gown"),
            8,
            "E203",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
