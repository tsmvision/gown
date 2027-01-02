use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn scalar_operations_preserve_width_and_memory_order() {
    let src = include_str!("../../../tests/stdlib/api/sync/atomic.gown");
    for source in [
        src.to_owned(),
        src.replace("\"sync/atomic\"", "a \"sync/atomic\"")
            .replace("atomic.", "a."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        assert_eq!(
            ir.lines()
                .filter(|l| l.starts_with("define internal ") && l.contains("@gown.atomic."))
                .count(),
            86
        );
        for word in ["i32", "i64"] {
            for op in ["xchg", "add", "or", "and"] {
                assert!(ir.contains(&format!("atomicrmw {op} ptr %address, {word} %arg seq_cst")));
            }
            assert!(ir.contains(&format!("store atomic {word} %arg, ptr %address seq_cst")));
            assert!(ir.contains(&format!("load atomic {word}, ptr %address seq_cst")));
            assert!(ir.contains(&format!(
                "cmpxchg ptr %address, {word} %arg, {word} %new seq_cst seq_cst"
            )));
        }
        let load = ir
            .split_once("define internal i32 @gown.atomic.Int32.Load(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(load.contains("ret i32 0"));
        assert!(!load.contains("@sync.ensure"));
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
fn raw_borrows_do_not_require_a_shared_state() {
    let ir = emit_llvm(
        r#"package main
import "sync/atomic"
func main() {
    var n int32
    println(atomic.AddInt32(&mut n, 1))
}"#,
    )
    .unwrap();
    assert!(ir.contains("define internal i32 @gown.atomic.AddInt32(ptr %address, i32 %arg)"));
    assert!(!ir.contains("@sync.ensure"));
    assert!(!ir.contains("@gown.atomic.Int32.Add"));
    let worker = emit_llvm(include_str!("../../../tests/scheduler/atomic.gown")).unwrap();
    assert!(worker.contains("call ptr @gown.sync.share("));
    assert!(worker.contains("call void @sync.release("));
    emit_llvm(include_str!("../../../tests/stdlib/atomic.gown")).unwrap();
}

#[test]
fn wrong_atomic_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/atomic-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/atomic-assign.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/atomic-width.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-boolean.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/atomic-method.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/atomic-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/atomic-raw.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-conflict.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/atomic-wrong.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-literal.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomic-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
