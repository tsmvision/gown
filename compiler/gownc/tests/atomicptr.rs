use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn a_pointer_retains_an_independent_target() {
    let src = include_str!("../../../tests/pass/go-atomicptr.gown");
    for source in [
        src.to_owned(),
        src.replace("\"sync/atomic\"", "a1 \"sync/atomic\"")
            .replace("atomic.", "a1."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        assert!(ir.contains("call void @atomic.pointer.release("));
        assert!(ir.contains("cmpxchg ptr %field, ptr %expected, ptr %next seq_cst seq_cst"));
        assert!(ir.contains("atomicrmw xchg ptr %field, ptr %next seq_cst"));
        let load = ir
            .split_once("@gown.atomic.Pointer.Load(ptr %slot) {")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let before = load
            .split_once("call ptr @gown.sync.share(ptr %field)")
            .unwrap();
        assert!(before.0.contains("call void @sync.gate("));
        assert!(before.1.contains("call void @sync.ungate("));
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
    let counters = emit_llvm(include_str!("../../../tests/pass/go-atomic.gown")).unwrap();
    assert!(!counters.contains("@atomic.pointer.release("));
    emit_llvm(include_str!("../../../tests/stdlib/atomicptr.gown")).unwrap();
}

#[test]
fn wrong_atomicptr_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/atomicptr-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-bool.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-cycle.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-new.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-loan.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-raw.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-worker.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-wrong.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-conflict.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-integer.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicptr-result.gown"),
            8,
            "E205",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
