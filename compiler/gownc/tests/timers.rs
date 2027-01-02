use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn timer_and_ticker_controllers_return_separate_receive_handles() {
    let src = include_str!("../../../tests/pass/go-timers.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.NewTimer",
            "time.NewTicker",
            "time.Timer.Stop",
            "time.Timer.Reset",
            "time.Ticker.Stop",
            "time.Ticker.Reset",
            "time.timerOutput",
        ] {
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
fn timers_require_std_and_retain_their_type_in_move_diagnostics() {
    let src = include_str!("../../../tests/pass/go-timers.gown");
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
    for (src, kind) in [
        (
            include_str!("../../../tests/fail/timers-moved.gown"),
            "timer",
        ),
        (
            include_str!("../../../tests/fail/timers-copied.gown"),
            "ticker",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert!(err.message.contains(&format!("moved {kind} ")));
        assert_eq!(err.related[0].0.line, 8);
    }
}

#[test]
fn wrong_timers_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/timers-send.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-close.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-assign.gown"),
            8,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/timers-mutable.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-duration.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timers-timer.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timers-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/timers-copied.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/timers-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timers-shared.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/timers-worker.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/timers-zero.gown"),
            8,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/timers-negative.gown"),
            8,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/timers-computed.gown"),
            9,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/timers-result.gown"),
            8,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
