use gownc::{check, check_with, emit_llvm, emit_llvm_with_packages, Options, Package, Profile};

#[test]
fn detailed_errors_share_one_parser_across_time_aliases() {
    let src = include_str!("../../../tests/pass/go-parseerror.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.ParseDetailed",
            "time.ParseInLocationDetailed",
            "time.parseWithFields",
            "time.parseIn",
            "time.formatParseError",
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
fn imported_parse_errors_keep_their_identity_when_forwarded() {
    let a = Package {
        path: "example/dates",
        source: r#"package dates
import clock "time"
type Entry struct { Problem clock.ParseError }
func Detail(s &string) clock.ParseError {
    _, p, _ := clock.ParseDetailed(clock.DateOnly, s)
    return p
}"#,
    };
    let b = Package {
        path: "example/rows",
        source: r#"package rows
import "example/dates"
import "time"
func Read() time.ParseError { return dates.Detail("2024-02-31") }"#,
    };
    let src = r#"package main
import "example/rows"
import t "time"
type Record struct { Message string }
func main() {
    var detail t.ParseError = rows.Read()
    println(detail.Error())
    println(detail.Value)
}"#;
    for packages in [[a, b], [b, a]] {
        let ir = emit_llvm_with_packages(src, Options::default(), &packages).unwrap();
        assert_eq!(
            ir.lines()
                .filter(|l| l.starts_with("define ") && l.contains("@gown.time.parseIn("))
                .count(),
            1
        );
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                include_str!("../../../tests/pass/go-parseerror.gown"),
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
fn wrong_parseerror_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/parseerror-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/parseerror-field.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/parseerror-receiver.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/parseerror-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/parseerror-location.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/parseerror-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/parseerror-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/parseerror-moved.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/parseerror-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/parseerror-partial.gown"),
            7,
            "E205",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
