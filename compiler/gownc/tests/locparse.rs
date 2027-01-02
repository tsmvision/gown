use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn both_parsers_use_the_same_scanner_and_zone_lookup() {
    let src = include_str!("../../../tests/pass/go-locparse.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.ParseInLocation",
            "time.Parse",
            "time.parseIn",
            "time.lookupName",
            "time.finishTime",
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
fn inputs_are_borrowed_only_during_parsing() {
    let src = r#"package main
import "time"
func main() {
    input := "2024-02-29"
    layout := time.DateOnly
    loc := time.Local
    t,err := time.ParseInLocation(layout,input,loc)
    layout = "other"
    input = "other"
    loc = time.UTC
    if err == nil { println(t.Year()) }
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
fn wrong_locparse_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/locparse-integer.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locparse-value.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locparse-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locparse-timestamp.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locparse-result.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locparse-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/locparse-mutable.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/locparse-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/locparse-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
