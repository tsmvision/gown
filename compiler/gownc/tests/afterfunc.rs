use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn callback_timers_use_repeatable_worker_packets() {
    let src = include_str!("../../../tests/pass/go-afterfunc.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in ["time.Timer.Stop", "time.Timer.Reset", "time.timerOutput"] {
            let symbol = format!("@gown.{name}(");
            assert_eq!(
                ir.lines()
                    .filter(|line| line.starts_with("define ") && line.contains(&symbol))
                    .count(),
                1,
                "{name}"
            );
        }
    }
}

#[test]
fn a_function_timer_requires_the_host_profile() {
    let src = include_str!("../../../tests/pass/go-afterfunc.gown");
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
fn callback_support_is_only_emitted_for_reachable_schedules() {
    let plain = emit_llvm(include_str!("../../../tests/pass/go-timers.gown")).unwrap();
    assert!(!plain.contains("@after.wait("));
    let source = include_str!("../../../tests/pass/go-afterfunc.gown");
    for pool_tasks in [false, true] {
        let ir = gownc::emit_llvm_with(
            source,
            Options {
                pool_tasks,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            ir.contains("call void @gown_task_submit(ptr @after.wait"),
            pool_tasks
        );
        assert_eq!(
            ir.contains("call void @task.start(ptr @after.wait"),
            !pool_tasks
        );
        assert!(ir.contains("call ptr @chan.retain(ptr %v0)"));
        assert!(ir.contains("call void @chan.release(ptr %v0)"));
        assert_eq!(
            ir.matches("define internal ptr @after.new.never(").count(),
            1
        );
    }
}

#[test]
fn resetting_a_callback_cannot_duplicate_a_unique_owner() {
    let err = check(include_str!("../../../tests/fail/afterfunc-owner.gown")).unwrap_err();
    assert!(err.message.contains("captured owner 'b'"));
    assert_eq!(err.code, "E207");
}

#[test]
fn native_pause_symbols_are_reserved_on_every_host() {
    for name in ["nanosleep", "Sleep"] {
        let source = format!("package main\nextern \"C\" {{ func {name}() }}\nfunc main() {{}}");
        let error = check(&source).unwrap_err();
        assert_eq!(error.code, "E301");
        assert_eq!(error, emit_llvm(&source).unwrap_err());
    }
}

#[test]
fn wrong_afterfunc_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/afterfunc-arity.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-duration.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-parameter.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-result.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-borrow.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-owner.gown"),
            11,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-timer.gown"),
            11,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-moved.gown"),
            12,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-defer.gown"),
            10,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-go.gown"),
            10,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/afterfunc-shadow.gown"),
            10,
            "E101",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
