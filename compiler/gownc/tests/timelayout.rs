use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn time_parsing_and_output_share_one_layout_scanner() {
    let src = include_str!("../../../tests/pass/go-timelayout.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.Parse",
            "time.Time.AppendFormat",
            "time.Time.Format",
            "time.token",
            "time.numericZone",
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
fn append_consumes_only_the_destination() {
    let src = r#"package main
import "time"
func main() {
    var t time.Time
    layout := time.DateOnly
    prefix := []byte{1}
    b := t.AppendFormat(prefix, layout)
    layout = time.TimeOnly
    t.YearDay()
    println(len(b))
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
fn wrong_timelayout_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/timelayout-args.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timelayout-format.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timelayout-target.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timelayout-moved.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/timelayout-view.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timelayout-time.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timelayout-type.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timelayout-clock.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timelayout-token.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timelayout-worker.gown"),
            10,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
