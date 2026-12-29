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

const VALUES: Package<'static> = Package {
    path: "demo/values",
    source: include_str!("../../../examples/local/values.gown"),
};
const GENERIC: &str = include_str!("../../../examples/local/generic.gown");

#[test]
fn typed_imports_preserve_specializations_and_argument_evaluation() {
    let opts = Options::default();
    let ir = emit_llvm_with_packages(GENERIC, opts, &[VALUES]).unwrap();
    assert!(!ir.contains("Raise.bool"));
    assert!(ir.contains("call i64 @gown.local.0.Max.int("));
    assert!(ir.contains("call void @gown.local.0.Raise.uint32("));
    assert!(ir.contains("call i64 @gown.local.0.Same.bool("));
    let alias = GENERIC
        .replace("v \"demo", "other \"demo")
        .replace("v.", "other.");
    assert_eq!(
        emit_llvm_with_packages(&alias, opts, &[VALUES]).unwrap(),
        ir
    );
    let middle = Package {
        path: "demo/helper",
        source:
            "package helper\nimport m \"demo/values\"\nfunc N(n int) int { return m.Max(n, 7) }",
    };
    let src = "package main
import (v \"demo/values\"; \"demo/helper\")
func Index(count &mut int) int { *count++; return 0 }
func main() {
    a := [1]int{1}
    var count int
    v.Raise(&mut a[Index(&mut count)], helper.N(42))
    v.Same(a[0], a[0])
}";
    let ir = emit_llvm_with_packages(
        src,
        Options {
            profile: Profile::Core,
            ..opts
        },
        &[VALUES, middle],
    )
    .unwrap();
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 1);
    assert_eq!(
        ir.matches("define internal i64 @gown.local.0.Max.int(")
            .count(),
        1
    );
    assert!(!ir.contains("@calloc"));
}

#[test]
fn constraint_errors_point_to_the_caller_and_bad_bodies_to_the_package() {
    for call in ["v.Max(true, false)", "v.Max[bool](true, false)"] {
        let src = GENERIC.replace("v.Max[int64](42, 7)", call);
        let d = reject(&src, &[VALUES], None, "E102").diagnostic;
        assert_eq!((d.span.line, d.related[0].0.line), (7, 3));
        assert!(d.message.contains("v.Max") && !d.message.contains("local."));
        assert!(d.related[0].1.contains("int | uint32"));
    }
    let bad = Package {
        source: "package values\nfunc Bad[T int | bool](a, b T) bool { return a < b }",
        ..VALUES
    };
    let d = reject(GENERIC, &[bad], Some(0), "E102").diagnostic;
    assert_eq!(d.span.line, 2);
    assert!(d.related.iter().any(|(_, note)| note.contains("Bad[bool]")));
    let private = Package {
        source: "package values\nfunc max[T int](a T) T { return a }\nfunc Value(n int) int { return max(n) }",
        ..VALUES
    };
    for (call, code) in [
        ("v.max(1)", "E101"),
        ("v.max[int](1)", "E101"),
        ("v.Value[int](1)", "E102"),
    ] {
        let src = format!("package main\nimport v \"demo/values\"\nfunc main() {{ {call} }}");
        reject(&src, &[private], None, code);
    }
}

#[test]
fn imported_generics_check_aliasing_and_permissions_before_emission() {
    for (before, after, code) in [
        ("v.Raise(&mut n", "v.Raise(n", "E203"),
        ("v.Raise[uint32](&mut word", "v.Raise[uint32](word", "E203"),
        ("v.Same(word, word)", "v.Same(&mut word, word)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[uint32](42, 7)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[int](42)", "E102"),
        ("v.Max[int64](42, 7)", "v.Max[byte](42, 7)", "E002"),
        ("v.Max[int64](42, 7)", "v.Max()", "E102"),
        ("v.Raise(&mut n", "r := &n; v.Raise(&mut n", "E201"),
    ] {
        let src = GENERIC.replace(before, after).replace(
            "println(n)",
            if code == "E201" {
                "println(*r)"
            } else {
                "println(n)"
            },
        );
        reject(&src, &[VALUES], None, code);
    }
    let values = Package {
        source: "package values\nfunc Swap[T any](a, b &mut T) { *a, *b = *b, *a }",
        ..VALUES
    };
    for call in ["values.Swap", "values.Swap[int64]"] {
        let src = format!("package main\nimport \"demo/values\"\nfunc main() {{ n := 0; {call}(&mut n, &mut n) }}");
        reject(&src, &[values], None, "E201");
    }
}
