use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn interval_boundaries_share_the_location_rules() {
    let src = include_str!("../../../tests/pass/go-zonebounds.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.Time.ZoneBounds",
            "time.localBounds",
            "time.lookupZone",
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
fn the_interval_query_requires_the_host_profile() {
    let src = include_str!("../../../tests/pass/go-zonebounds.gown");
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
fn an_ambient_lookup_can_resolve_the_named_tz_setting() {
    let ir = emit_llvm(
        r#"package main
import "time"
func main() {
    here := time.Unix(0, 0)
    start, end := here.ZoneBounds()
    println(start.Unix())
    println(end.Unix())
}"#,
    )
    .unwrap();
    assert_eq!(ir.matches("[408468 x i8]").count(), 1);
    assert!(ir.contains("@gown.internal.rawEnv("));
}

#[test]
fn wrong_zonebounds_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/zonebounds-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-receiver.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-count.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-env.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zonebounds-borrow.gown"),
            8,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
