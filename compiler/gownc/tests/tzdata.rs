use gownc::{check, check_with, emit_llvm, emit_llvm_with_packages, Options, Package, Profile};

fn archives(ir: &str) -> usize {
    let bytes = include_bytes!("../../../src/time/tzdata/zoneinfo.zip");
    ir.matches(&format!("[{} x i8]", bytes.len() + 1)).count()
}

#[test]
fn explicit_data_survives_without_clock_calls() {
    let source = include_str!("../../../tests/stdlib/api/time/tzdata.gown");
    for import in [
        "\"time/tzdata\"",
        "_ \"time/tzdata\"",
        "zones \"time/tzdata\"",
        "(_ \"embed\"; _ \"time/tzdata\")",
    ] {
        let ir = emit_llvm(&source.replace("\"time/tzdata\"", import)).unwrap();
        assert_eq!(archives(&ir), 1);
        assert_eq!(ir.matches("@llvm.used =").count(), 1);
        assert!(!ir.contains("@gown.time.tzByte("));
    }
}

#[test]
fn reachable_data_is_shared_across_packages_and_time_lookups() {
    let leaf = Package {
        path: "demo/zones",
        source: "package zones\nimport _ \"time/tzdata\"\nfunc Ready() int { return 1 }\n",
    };
    let root = "package main\nimport \"demo/zones\"\nfunc main() { println(zones.Ready()) }\n";
    let compile = |s| emit_llvm_with_packages(s, Options::default(), &[leaf]).unwrap();
    let absent = compile("package main\nfunc main() {}\n");
    assert_eq!(archives(&absent), 0);
    assert!(!absent.contains("@llvm.used"));
    assert_eq!(archives(&compile(root)), 1);
    let direct = include_str!("../../../tests/pass/go-tzdata.gown")
        .replace("import (", "import (\n\t\"demo/zones\"");
    let ir = compile(&direct);
    assert_eq!(archives(&ir), 1);
    assert!(ir.contains("@gown.time.tzByte("));
    assert_eq!(ir.matches("@llvm.used =").count(), 1);
}

#[test]
fn the_catalog_reserves_the_data_package_and_checks_profiles() {
    let path = "time/tzdata";
    assert!(!gownc::is_local_package_path(path));
    assert_eq!(gownc::standard_packages().filter(|p| *p == path).count(), 1);
    let source = "package main\nimport _ \"time/tzdata\"\nfunc main() {}\n";
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        let err = check_with(source, opts).unwrap_err();
        assert_eq!(err.code, "E302");
        assert_eq!(err, gownc::emit_llvm_with(source, opts).unwrap_err());
    }
    let fake = Package {
        path,
        source: "package tzdata\n",
    };
    assert_eq!(
        emit_llvm_with_packages(source, Options::default(), &[fake])
            .unwrap_err()
            .diagnostic
            .code,
        "E101"
    );
}

#[test]
fn wrong_tzdata_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tzdata-duplicate.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tzdata-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tzdata-name.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tzdata-alias.gown"),
            5,
            "E101",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
