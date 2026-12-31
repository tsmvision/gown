use gownc::{check, check_with, emit_llvm, emit_llvm_with, Diagnostic, Options, Profile};

const CANCEL: &str = include_str!("../../../examples/cancel.gown");
const TIME: &str = include_str!("../../../tests/pass/deadlines.gown");

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn calendar_stamps_preserve_clock_readings_across_channels() {
    let source = include_str!("../../../tests/pass/go-time.gown");
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("@chan.make(i64 2, i64 6, ptr null)"));
    assert!(ir.contains("call %instant @clock.wall("));
    assert!(ir.contains(if cfg!(windows) {
        "@GetSystemTimeAsFileTime"
    } else {
        "@clock_gettime(i32 0,"
    }));
    let d = reject(include_str!("../../../tests/fail/time-unix.gown"), "E102");
    assert_eq!(d.span.line, 6);
}

#[test]
fn time_layouts_are_qualified_immutable_strings() {
    let source = include_str!("../../../tests/pass/go-time-layouts.gown");
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("call void @gown.expect("));
    let bad = include_str!("../../../tests/fail/time-constant.gown");
    let d = reject(bad, "E202");
    assert_eq!((d.span.line, d.related[0].0.line), (6, 3));
    let missing = source.replace("clock.RFC822Z", "clock.UnknownLayout");
    let err = check(&missing).unwrap_err();
    assert_eq!(emit_llvm(&missing).unwrap_err(), err);
}

#[test]
fn cancellation_does_not_undo_an_ownership_transfer() {
    let d = reject(include_str!("../../../tests/fail/cancel-move.gown"), "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (12, 10));
    let d = reject(
        include_str!("../../../tests/fail/cancel-close.gown"),
        "E102",
    );
    assert_eq!(d.span.line, 8);
    reject(&CANCEL.replace("cancel()", "cancel(1)"), "E102");
    reject(
        &TIME.replace("time.After(delay)", "time.After(true)"),
        "E102",
    );
    reject(&TIME.replace("ch <- struct{}{}", "ch <- 0"), "E102");
    reject(
        &TIME.replace("tick, ok := <-alarm", "close(alarm); tick, ok := <-alarm"),
        "E102",
    );
}

#[test]
fn timers_use_receive_only_handles_and_the_monotonic_host_clock() {
    for src in [CANCEL, TIME, include_str!("../../../tests/clock.gown")] {
        check(src).unwrap();
        let ir = emit_llvm(src).unwrap();
        assert!(ir.contains("call void @time.observe("));
        assert!(ir.contains("call i64 @clock.now("));
        assert!(ir.contains(if cfg!(windows) {
            "@GetTickCount64"
        } else {
            "@clock_gettime"
        }));
    }
    let plain = emit_llvm(include_str!("../../../examples/select.gown")).unwrap();
    assert!(!plain.contains("@clock.now("));
}

#[test]
fn context_and_time_are_standard_packages() {
    let source = r#"package main
import c "context"
import t "time"
func stop(cancel c.CancelFunc) { cancel() }
func main() {
    ctx, cancel := c.WithTimeout(c.Background(), t.Duration(10))
    var done <-chan struct{} = ctx.Done()
    var timer <-chan t.Time = t.After(t.Second)
    go stop(cancel)
    select { case <-done: case <-timer: }
}"#;
    check(source).unwrap();
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        for src in [
            CANCEL,
            "package main\nimport \"time\"\nfunc main() { t := time.Now() }",
        ] {
            let d = check_with(src, opts).unwrap_err();
            assert_eq!(d.code, "E302");
            assert_eq!(emit_llvm_with(src, opts).unwrap_err(), d);
        }
    }
}
