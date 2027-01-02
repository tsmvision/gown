use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn daylight_queries_share_the_host_timestamp_rules() {
    let src = include_str!("../../../tests/pass/go-daylight.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in ["time.Time.IsDST", "time.localZoneInfo", "time.hostZone"] {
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
fn the_daylight_query_requires_the_host_profile() {
    let src = include_str!("../../../tests/pass/go-daylight.gown");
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
fn wrong_daylight_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/daylight-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/daylight-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/daylight-receiver.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/daylight-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/daylight-borrow.gown"),
            8,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
