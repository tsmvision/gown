use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn values_follow_the_original_chain_but_signals_respect_without_cancel() {
    let source = include_str!("../../../tests/pass/go-ctxvalue.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"context\"", "c \"context\"")
            .replace("context.", "c."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        let value = ir
            .split_once("define internal { i64, i64 } @gown.context.Context.Value(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(value.contains("%parent = load ptr, ptr %meta"));
        assert!(!value.contains("call ptr @context.signal("));
        for name in [
            "@gown.context.Context.Done(",
            "@gown.context.Context.Err(",
            "@time.observe(",
        ] {
            let body = ir
                .lines()
                .skip_while(|s| !s.starts_with("define ") || !s.contains(name))
                .take_while(|s| *s != "}")
                .collect::<Vec<_>>()
                .join("\n");
            assert!(body.contains("call ptr @context.signal("), "{name}");
        }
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
fn the_worker_holds_a_context_handle_and_cannot_keep_a_borrow() {
    let src = include_str!("../../../tests/scheduler/ctxvalue.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call ptr @chan.retain("));
    assert!(ir.contains("call void @chan.release("));
    let plain = emit_llvm(include_str!("../../../examples/select.gown")).unwrap();
    assert!(!plain.contains("@context.wrap("));
}

#[test]
fn a_value_context_can_be_replaced_by_its_child_in_a_loop() {
    emit_llvm(include_str!("../../../tests/stdlib/ctxvalue.gown")).unwrap();
    emit_llvm(include_str!("../../../tests/stdlib/api/context.gown")).unwrap();
}

#[test]
fn wrong_ctxvalue_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ctxvalue-todo.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-count.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-parent.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-key.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-value.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-nil.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-lookup.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-missing.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-single.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-without.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-detach.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-close.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-send.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-escape.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ctxvalue-moved.gown"),
            9,
            "E204",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
