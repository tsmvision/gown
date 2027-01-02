use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn publication_uses_a_marker_separate_from_the_payload() {
    let src = include_str!("../../../tests/pass/go-atomicvalue.gown");
    for source in [
        src.to_owned(),
        src.replace("\"sync/atomic\"", "a \"sync/atomic\"")
            .replace("atomic.", "a."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        assert!(ir.contains("call i64 @gown.internal.atomicValueInit(ptr"));
        assert!(ir.contains("call i64 @gown.atomic.Value.CompareAndSwap(ptr"));
        assert!(ir.contains("cmpxchg ptr %status, i64 0, i64 1 seq_cst seq_cst"));
        assert!(ir.contains("store atomic i64 %new, ptr %data seq_cst, align 8\n  store atomic i64 2, ptr %status seq_cst"));
        assert!(ir.contains("cmpxchg ptr %data, i64 %old, i64 %new seq_cst seq_cst"));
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
    assert!(!counters.contains("@atomic.publish("));
    emit_llvm(include_str!("../../../tests/stdlib/atomicvalue.gown")).unwrap();
}

#[test]
fn only_the_expected_value_may_be_nil() {
    for src in [
        include_str!("../../../tests/fail/atomicvalue-nil.gown"),
        include_str!("../../../tests/fail/atomicvalue-new.gown"),
        include_str!("../../../tests/fail/atomicvalue-swap.gown"),
        include_str!("../../../tests/fail/atomicvalue-init.gown"),
    ] {
        let diag = check(src).unwrap_err();
        assert!(diag.message.contains("cannot store nil"));
        assert_eq!(diag, emit_llvm(src).unwrap_err());
    }
}

#[test]
fn wrong_atomicvalue_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/atomicvalue-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-nil.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-swap.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-new.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-init.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-loan.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-internal.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/atomicvalue-worker.gown"),
            8,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
