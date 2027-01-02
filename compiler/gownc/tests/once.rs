use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn the_winner_publishes_only_after_the_initializer_returns() {
    let source = include_str!("../../../tests/pass/go-once.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "initpkg \"sync\"")
            .replace("sync.", "initpkg."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        let body = ir
            .split_once("define internal void @gown.initialize(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let begin = body.find("call i64 @gown.sync.onceEnter(").unwrap();
        let init = body.find("call void @gown.literal.").unwrap();
        let finish = body.find("call void @gown.sync.onceDone(").unwrap();
        assert!(begin < init && init < finish);
        assert!(ir.contains("load atomic i64, ptr %state acquire"));
        assert!(ir.contains("store atomic i64 2, ptr %state release"));
        assert!(!ir.contains("define internal i64 @mutex.take("));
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
fn synchronous_captures_reborrow_values_and_keep_explicit_references() {
    let src = r#"package main
import "sync"
func bump(n &mut int) { *n++ }
func main() {
    var start sync.Once
    var nested sync.Once
    n := 0
    m := 1
    p := &m
    start.Do(func() {
        bump(&mut n)
        nested.Do(func() { n += *p })
    })
    println(n)
}"#;
    emit_llvm(src).unwrap();
    for bad in [
        src.replace("bump(&mut n)", "bump(n)"),
        src.replace("n += *p", "*p += n"),
    ] {
        let error = check(&bad).unwrap_err();
        assert_eq!(error, emit_llvm(&bad).unwrap_err());
        assert!(matches!(error.code, "E202" | "E203"));
    }
}

#[test]
fn a_nested_initializer_captures_the_original_worker_bindings() {
    let src = include_str!("../../../tests/scheduler/once.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call ptr @gown.sync.share("));
    let invalid = src.replace(
        "defer close(finished)",
        "defer close(finished)\n                once.Do(func() {})",
    );
    assert_eq!(check(&invalid).unwrap_err().code, "E210");
}

#[test]
fn a_plain_initializer_needs_no_background_task() {
    let src = r#"package main
import "sync"
func work() {}
func main() { var init sync.Once; init.Do(work) }"#;
    let ir = emit_llvm(src).unwrap();
    assert!(!ir.contains("call i32 @pthread_create("));
    assert!(!ir.contains("call void @task.launch."));
    assert!(!ir.contains("define internal void @group.finish("));
}

#[test]
fn wrong_once_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/once-arity.gown"),
            7,
            "E102",
        ),
        (include_str!("../../../tests/fail/once-arg.gown"), 7, "E102"),
        (
            include_str!("../../../tests/fail/once-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/once-extra.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/once-shadow.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/once-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/once-reenter.gown"),
            7,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/once-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/once-owner.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/once-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/once-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/once-reader.gown"),
            9,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/once-escape.gown"),
            8,
            "E207",
        ),
        (include_str!("../../../tests/fail/once-go.gown"), 7, "E207"),
        (
            include_str!("../../../tests/fail/once-defer.gown"),
            7,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/once-dereference.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/once-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/once-returning.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/once-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
