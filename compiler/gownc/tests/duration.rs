use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn duration_conversion_is_shared_by_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-duration.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.ParseDuration",
            "time.FormatDuration",
            "time.durationDigits",
            "time.formatNano",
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
fn duration_text_outlives_the_input() {
    let src = r#"package main
import "time"
func main() {
    input := "1s"
    d, err := time.ParseDuration(input)
    input = "3s"
    label := time.FormatDuration(d)
    println(label)
}"#;
    check(src).unwrap();
    assert_eq!(
        check_with(
            src,
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            }
        )
        .unwrap_err()
        .code,
        "E302"
    );
}

#[test]
fn wrong_duration_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/duration-arg.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/duration-missing.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/duration-tuple.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/duration-format.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/duration-unit.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/duration-digits.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/duration-mut.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/duration-move.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/duration-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/duration-worker.gown"),
            8,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
