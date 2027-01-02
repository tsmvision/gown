use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn the_location_loader_resolves_through_an_import_alias() {
    let src = include_str!("../../../tests/pass/go-locationdata.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        assert_eq!(ir.matches("[408468 x i8]").count(), 1);
        for name in [
            "time.LoadLocation",
            "time.lookupZone",
            "time.tzByte",
            "time.extendZone",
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
fn the_named_location_uses_the_host_profile() {
    let src = include_str!("../../../tests/pass/go-locationdata.gown");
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
fn ordinary_clock_code_does_not_embed_the_zone_archive() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-daylight.gown")).unwrap();
    assert!(!ir.contains("[408468 x i8]"));
    let data = include_bytes!("../../../src/time/tzdata/zoneinfo.zip");
    assert_eq!(&data[..4], b"PK\x03\x04");
    assert_eq!(data.len(), 408467);
}

#[test]
fn wrong_locationdata_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/locationdata-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locationdata-input.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locationdata-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locationdata-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locationdata-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/locationdata-size.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/locationdata-zone.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/locationdata-borrow.gown"),
            8,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
