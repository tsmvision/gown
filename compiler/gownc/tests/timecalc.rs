use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn time_aliases_emit_one_set_of_calendar_and_duration_functions() {
    let src = include_str!("../../../tests/pass/go-timecalc.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.DurationAbs",
            "time.DurationTruncate",
            "time.DurationRound",
            "time.DurationNanoseconds",
            "time.DurationMicroseconds",
            "time.DurationMilliseconds",
            "time.DurationSeconds",
            "time.DurationMinutes",
            "time.DurationHours",
            "time.FormatMonth",
            "time.FormatWeekday",
            "time.Time.GoString",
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
fn debug_text_outlives_a_borrowed_timestamp() {
    let src = r#"package main
import "time"
func describe(stamp &time.Time) string { return stamp.GoString() }
func main() {
    var stamp time.Time
    text := describe(stamp)
    stamp = time.Now()
    println(text)
}"#;
    check(src).unwrap();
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
fn wrong_timecalc_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/timecalc-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-scale.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-numeric.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-name.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-weekday.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-debug.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timecalc-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timecalc-borrow.gown"),
            9,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
