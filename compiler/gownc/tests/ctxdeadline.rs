use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn absolute_times_keep_their_zone_and_monotonic_reading_after_cancellation() {
    let source = include_str!("../../../tests/pass/go-ctxdeadline.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"context\"", "c \"context\"")
            .replace("context.", "c."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        assert!(ir.contains("call { %instant, i64 } @gown.context.Context.Deadline("));
        assert!(ir.contains("call { ptr, ptr } @gown.context.WithDeadline("));
        assert!(ir.contains("store %instant %d, ptr %location"));
        assert!(ir.contains("call i1 @context.earlier("));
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
fn inherited_timestamps_do_not_require_an_explicit_time_import() {
    let source = include_str!("../../../tests/stdlib/api/context.gown");
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("call { ptr, ptr } @gown.context.WithDeadline("));
    assert!(!ir.contains("@net.ticks("));
    emit_llvm(include_str!("../../../tests/scheduler/ctxdeadline.gown")).unwrap();
    emit_llvm(include_str!("../../../tests/stdlib/ctxdeadline.gown")).unwrap();
}

#[test]
fn sockets_and_contexts_share_clock_projection_but_disagree_on_zero() {
    let ir = emit_llvm(include_str!("../../../tests/data/net/deadlines.gown")).unwrap();
    assert_eq!(ir.matches("define internal i64 @time.project(").count(), 1);
    assert!(ir.matches("call i64 @time.project(").count() >= 2);
    let net = ir
        .split_once("define internal i64 @net.ticks(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    assert!(net.contains("ret i64 0"));
    assert!(net.contains("call i64 @time.project("));
}

#[test]
fn wrong_ctxdeadline_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ctxdeadline-count.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-type.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-parent.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-duration.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-extra.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-pair.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-flag.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-mix.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-borrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-escape.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-one.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-cancel.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-close.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxdeadline-unpack.gown"),
            11,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
