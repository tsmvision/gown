use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn caller_supplied_files_share_the_location_lookup() {
    let src = include_str!("../../../tests/pass/go-zonefile.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.LoadLocationFromTZData",
            "time.keepZone",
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
fn zone_data_requires_the_host_profile() {
    let src = include_str!("../../../tests/pass/go-zonefile.gown");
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
fn the_module_owns_dynamic_data_only_when_needed() {
    let program = include_str!("../../../tests/scheduler/zonefile.gown");
    for pool_tasks in [false, true] {
        let ir = gownc::emit_llvm_with(
            program,
            Options {
                pool_tasks,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(ir.contains("call void @tz.retain()"));
        assert!(ir.matches("call void @tz.release()").count() >= 2);
        assert!(ir.contains("cmpxchg ptr %slot"));
        assert!(!ir.contains("@llvm.global_dtors"));
        assert!(!ir.contains("[408468 x i8]"));
    }
    let archive = emit_llvm(include_str!("../../../tests/pass/go-locationdata.gown")).unwrap();
    assert!(!archive.contains("@tz.buckets"));
    assert!(!archive.contains("@tz.release"));
}

#[test]
fn the_library_releases_its_share_at_unload() {
    let src = r#"package zones
import "time"
func read(data &[]byte) (time.Location, error) {
    return time.LoadLocationFromTZData("local", data)
}"#;
    let ir = gownc::emit_llvm_with(
        src,
        Options {
            library: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(ir.contains("@llvm.global_dtors"));
    assert!(ir.contains("ptr @tz.release, ptr null"));
}

#[test]
fn wrong_zonefile_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/zonefile-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonefile-name.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonefile-payload.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonefile-count.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zonefile-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zonefile-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zonefile-moved.gown"),
            8,
            "E204",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
