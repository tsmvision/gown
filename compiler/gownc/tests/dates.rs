use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn location_aliases_keep_the_same_calendar_methods() {
    let src = include_str!("../../../tests/pass/go-dates.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.Date",
            "time.Time.AddDate",
            "time.Time.In",
            "time.Time.Location",
            "time.Location.String",
            "time.FixedZone",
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
fn a_location_survives_its_borrowed_name() {
    let src = r#"package main
import "time"
func main() {
    name := "Nine"
    zone, err := time.FixedZone(name, 9*time.Hour/time.Second)
    name = "changed"
    if err != nil { return }
    var t time.Time
    stamp := t.In(zone)
    loc := stamp.Location()
    println(loc.String())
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
fn wrong_dates_calls_and_borrows_fail_before_emission() {
    let constants = include_str!("../../../tests/fail/dates-constant.gown");
    check(&constants.replace("time.UTC + time.Local", "time.UTC == time.Local")).unwrap();
    for op in [
        "-time.Local",
        "int(time.UTC)",
        "^time.Local",
        "time.UTC + 1",
        "time.Local << 1",
    ] {
        let src = constants.replace("time.UTC + time.Local", op);
        let error = check(&src).unwrap_err();
        assert_eq!(error.code, "E102", "{op}");
        assert_eq!(error, emit_llvm(&src).unwrap_err());
    }
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/dates-implicit.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-time.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-args.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-assign.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-mutable.gown"),
            8,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/dates-addition.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-constant.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-compare.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-packed.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/dates-fields.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/dates-name.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/dates-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/dates-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
