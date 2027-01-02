use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn tick_and_sleep_share_the_monotonic_timer_channel() {
    let src = include_str!("../../../tests/pass/go-ticks.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in ["time.Tick", "time.After", "time.Sleep", "time.timerChannel"] {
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
fn timer_channels_keep_the_receive_direction_and_require_the_clock() {
    let src = r#"package main
import "time"
func wait() <-chan time.Time {
    time.Sleep(0)
    return time.Tick(1)
}
func main() {
    alarm := wait()
    first := <-alarm
    println(first.Unix())
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call i64 @clock.now("));
    assert!(ir.contains("call i64 @chan.receive("));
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
fn wrong_ticks_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ticks-send.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-close.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-sleep.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-result.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-timer.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/ticks-cast.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ticks-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ticks-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
