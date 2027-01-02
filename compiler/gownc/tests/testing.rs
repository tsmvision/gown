use gownc::{
    check, check_with, check_with_packages, emit_llvm, emit_test_with_flags, test_cases, Options,
    Package, Profile, TestFlags,
};

fn switch(ir: &str, name: &str, on: bool) {
    let expected = format!(
        "define internal i64 @gown.testing.{name}() {{\nentry:\n  ret i64 {}\n}}",
        u8::from(on)
    );
    assert!(ir.contains(&expected), "{expected}");
}

#[test]
fn flags_belong_to_the_bundle_and_do_not_escape_the_test() {
    let helper = Package {
        path: "modes",
        source: r#"package modes
import s "testing"
func Active() bool { return s.Testing() }
func Small() bool { return s.Short() }
func Detail() bool { return s.Verbose() }"#,
    };
    let source = r#"package sample
import test "testing"
import "modes"
func TestImported(t &mut test.T){
    t.Check(modes.Active())
    t.Check(modes.Small()==test.Short())
    t.Check(modes.Detail()==test.Verbose())
}"#;
    let case = &test_cases(&[source], &[true]).unwrap()[0];
    for short in [true, false] {
        for verbose in [true, false] {
            let ir = emit_test_with_flags(
                &[source],
                case,
                Options::default(),
                &[helper],
                None,
                TestFlags { short, verbose },
            )
            .unwrap();
            switch(&ir, "Testing", true);
            switch(&ir, "Short", short);
            switch(&ir, "Verbose", verbose);
            assert_eq!(
                ir.matches("define internal i64 @gown.testing.Testing(")
                    .count(),
                1
            );
        }
    }
    let ordinary = include_str!("../../../tests/pass/go-testing.gown");
    for source in [
        ordinary.to_owned(),
        ordinary
            .replace("\"testing\"", "tlib \"testing\"")
            .replace("testing.", "tlib."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        for name in ["Testing", "Verbose", "Short"] {
            switch(&ir, name, false);
        }
    }
}

#[test]
fn standard_testing_has_one_reserved_path() {
    let src = include_str!("../../../tests/stdlib/api/testing.gown");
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
    let bogus = Package {
        path: "testing",
        source: "package testing\nfunc Testing() bool {return true}",
    };
    let d = check_with_packages(src, Options::default(), &[bogus]).unwrap_err();
    assert_eq!(d.diagnostic.code, "E101");
    emit_llvm(include_str!("../../../tests/stdlib/testing.gown")).unwrap();
}

#[test]
fn wrong_testing_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testing-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-short.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-init.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-width.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-kind.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testing-loan.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testing-worker.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/testing-position.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-arg.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testing-coverage.gown"),
            6,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
