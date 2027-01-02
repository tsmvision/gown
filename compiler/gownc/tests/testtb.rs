use gownc::{check, check_with, emit_llvm, emit_test, test_cases, Options, Profile};

#[test]
fn the_driver_assigns_each_test_its_own_name() {
    let src = include_str!("../../../tests/stdlib/testtb-modes_test.gown");
    let cases = test_cases(&[src], &[true]).unwrap();
    assert_eq!(cases.len(), 2);
    for case in &cases {
        let ir = emit_test(&[src], case, Options::default(), &[], None).unwrap();
        assert!(ir.contains("define internal %buf @gown.testing.runningTestName("));
        assert!(ir.contains("store ptr @gown.method.0.Error,"));
        assert!(ir.contains("store ptr @gown.method.0.Name,"));
    }
    let ordinary = include_str!("../../../tests/pass/go-testtb.gown");
    for source in [
        ordinary.to_owned(),
        ordinary
            .replace("\"testing\"", "unit \"testing\"")
            .replace("testing.", "unit."),
    ] {
        emit_llvm(&source).unwrap();
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                ordinary,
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
    emit_llvm(include_str!("../../../tests/stdlib/testtb.gown")).unwrap();
}

#[test]
fn local_types_cannot_supply_a_forged_test_state() {
    let fake = r#"package main
import "testing"
type Fake struct { x int }
func (t &mut Fake) Error(message &string, line int, column int) {}
func (t &mut Fake) Fail(line int, column int) {}
func (t &Fake) Failed() bool { return false }
func (t &mut Fake) Log(message &string) {}
func (t &Fake) Name() string { return "" }
func use(t &mut testing.TB) { t.Fail() }
func main() { var f Fake; use(&mut f) }"#;
    let err = check(fake).unwrap_err();
    assert!(
        err.message.contains("requires a borrowed testing.T"),
        "{err}"
    );
    assert_eq!(err, emit_llvm(fake).unwrap_err());
}

#[test]
fn wrong_testtb_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/testtb-log.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testtb-name.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testtb-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/testtb-access.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testtb-raw.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/testtb-readonly.gown"),
            5,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/testtb-fake.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testtb-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testtb-position.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/testtb-worker.gown"),
            5,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/testtb-result.gown"),
            5,
            "E101",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
