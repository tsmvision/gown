use gownc::{
    check_with_packages, emit_llvm_with_packages, Options, Package, PackageDiagnostic, Profile,
};

const MAIN: &str = include_str!("../../../examples/local/main.gown");
const COUNTER: Package<'static> = Package {
    path: "demo/counter",
    source: include_str!("../../../examples/local/counter.gown"),
};
const MATH: Package<'static> = Package {
    path: "demo/math",
    source: include_str!("../../../examples/local/math.gown"),
};

fn reject(src: &str, files: &[Package<'_>], file: Option<usize>, code: &str) -> PackageDiagnostic {
    let opts = Options::default();
    let e = check_with_packages(src, opts, files).expect_err(src);
    assert_eq!(e, emit_llvm_with_packages(src, opts, files).unwrap_err());
    assert_eq!(e.package, file, "{e:?}");
    assert_eq!(e.diagnostic.code, code, "{e:?}");
    e
}

#[test]
fn imports_have_private_names_and_share_reachable_definitions() {
    let unused = Package {
        path: "demo/unused",
        source: "invalid",
    };
    for files in [[MATH, COUNTER, unused], [COUNTER, MATH, unused]] {
        let ir = emit_llvm_with_packages(MAIN, Options::default(), &files).unwrap();
        assert_eq!(
            ir.lines()
                .filter(|l| l.starts_with("define ") && l.contains(".Add("))
                .count(),
            1
        );
        assert!(!ir.contains("demo/math"));
        let d = reject(
            &MAIN.replace("counter.Double", "counter.twice"),
            &files,
            None,
            "E101",
        );
        assert!(d.diagnostic.message.contains("twice"));
        reject(&MAIN.replace("&mut n", "n"), &files, None, "E203");
    }
    let source = "package main\nimport (a \"x/math\"; b \"y/math\")\nfunc main() { println(a.Add(1, b.Add(2, 3))) }";
    let a = Package {
        path: "x/math",
        ..MATH
    };
    let b = Package {
        path: "y/math",
        ..MATH
    };
    let ir = emit_llvm_with_packages(source, Options::default(), &[a, b]).unwrap();
    assert!(ir.contains("@gown.local.0.Add(") && ir.contains("@gown.local.1.Add("));
    reject(&source.replace("b \"y/", "a \"y/"), &[a, b], None, "E101");
}

#[test]
fn invalid_packages_report_their_own_source_and_cannot_replace_builtins() {
    let missing = reject(MAIN, &[COUNTER], Some(0), "E101");
    assert_eq!(missing.diagnostic.span.line, 3);
    let cycle = Package {
        source: "package math\nimport \"demo/counter\"",
        ..MATH
    };
    let d = reject(MAIN, &[COUNTER, cycle], Some(1), "E101");
    assert!(d.diagnostic.message.contains("cycle"));
    assert_eq!(d.diagnostic.span.line, 2);
    for path in [
        "slices",
        "encoding/json",
        "../counter",
        "abs//bad",
        "/counter",
        "demo/./counter",
    ] {
        reject(MAIN, &[Package { path, ..COUNTER }], Some(0), "E101");
    }
    reject(MAIN, &[COUNTER, COUNTER], Some(1), "E101");
    for (source, code) in [
        ("package other", "E101"),
        ("package math\nfunc Bad( {", "E002"),
        ("package math\nfunc Bad() { var a [1]int; a[1]++ }", "E104"),
        (
            "package math\nfunc hidden() { a := []int{1}; b := a; println(len(a)) }",
            "E204",
        ),
        (
            "package math\nfunc hidden() &[]int { a := []int{1}; return a[:] }",
            "E205",
        ),
        ("package math\nextern \"C\" { func f() }", "E301"),
    ] {
        reject(MAIN, &[COUNTER, Package { source, ..MATH }], Some(1), code);
    }
}

#[test]
fn imported_views_retain_their_source_and_profiles_apply_to_dependencies() {
    let source = "package main\nimport \"test/view\"\nfunc main() { a := []int{1}; v := view.All(a); a[0]++; println(len(v)) }";
    let view = Package {
        path: "test/view",
        source: "package view\nfunc All(a &[]int) &[]int { return a }",
    };
    reject(source, &[view], None, "E201");
    check_with_packages(
        &source.replace("a[0]++; println(len(v))", "println(len(v)); a[0]++"),
        Options::default(),
        &[view],
    )
    .unwrap();
    let core = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    let d = check_with_packages(source, core, &[view]).unwrap_err();
    assert_eq!(d.package, Some(0));
    assert_eq!(d.diagnostic.code, "E302");
    let ir = emit_llvm_with_packages(
        &MAIN.replace("println(m.Add(n, 4))", "m.Add(n, 4)"),
        core,
        &[COUNTER, MATH],
    )
    .unwrap();
    assert!(!ir.contains("@calloc") && !ir.contains("@printf"));
}
