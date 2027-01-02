use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn time_uses_the_shared_comparison_and_elapsed_implementations() {
    let src = include_str!("../../../tests/pass/go-timeunits.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.Since",
            "time.Until",
            "time.Time.Sub",
            "time.Time.Compare",
            "time.Time.Round",
            "time.Time.ISOWeek",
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
fn clock_access_is_limited_to_std_and_the_timestamp_is_copyable() {
    let src = r#"package main
import "time"
func main() {
    a := time.UnixMicro(-1)
    b := a
    time.Until(a)
    b.Compare(a)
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
fn wrong_timeunits_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/timeunits-compare.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timeunits-args.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timeunits-precision.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timeunits-tuple.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timeunits-constant.gown"),
            7,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/timeunits-clock.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timeunits-shift.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timeunits-view.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timeunits-until.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timeunits-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timeunits-layout.gown"),
            7,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
