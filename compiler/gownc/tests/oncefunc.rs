use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn shared_functions_drop_uncalled_owners_and_publish_only_after_the_call() {
    let source = include_str!("../../../tests/pass/go-oncefunc.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "lib \"sync\"")
            .replace("sync.", "lib."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        assert!(ir.contains("define internal void @once.release("));
        let drop = ir
            .split_once("define internal void @once.drop.literal.0.unused(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(drop.contains("call void @buf.drop("));
        let run = ir
            .split_once("define internal i64 @once.invoke.answer(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let call = run.find("call i64 @gown.answer(").unwrap();
        let store = run.find("store i64 %value, ptr %cache").unwrap();
        let publish = run.find("call void @gown.sync.onceDone(").unwrap();
        assert!(call < store && store < publish);
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                source,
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
fn deduplicate_entry_points_but_allocate_independent_caches() {
    let src = r#"package main
import "sync"
func number() int { return 42 }
func main() {
    a := sync.OnceValue(number)
    b := sync.OnceValue(number)
    a = sync.OnceValue(func() int { return 1 })
    println(a()+b())
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.matches("define internal ptr @once.make.number(").count(),
        1
    );
    assert_eq!(ir.matches("call ptr @once.make.number(").count(), 2);
    let invalid = src.replace("int { return 1 }", "bool { return true }");
    let d = check(&invalid).unwrap_err();
    assert!(d.message.contains("func() int") && d.message.contains("func() bool"));
}

#[test]
fn synchronous_once_needs_no_stored_wrapper() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-once.gown")).unwrap();
    assert!(!ir.contains("@once.release("));
    assert!(!ir.contains("@once.function("));
    emit_llvm(include_str!("../../../tests/scheduler/oncefunc.gown")).unwrap();
}

#[test]
fn only_copyable_results_cross_the_cache() {
    let src = r#"package main
import "sync"
func main() {
    get := sync.OnceValues(func() (int, error) {return 42, nil})
    x, err := get()
    if err == nil { println(x) }
}"#;
    emit_llvm(src).unwrap();
    let owned = src.replace(
        "(int, error) {return 42, nil}",
        "(int, []byte) {return 42, []byte{1}}",
    );
    let d = check(&owned).unwrap_err();
    assert_eq!(d.code, "E205");
    assert!(d.message.contains("repeatedly return"));
    assert_eq!(d, emit_llvm(&owned).unwrap_err());
}

#[test]
fn wrong_oncefunc_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/oncefunc-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-parameter.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-result.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-missing.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-pair.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-call.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-extra.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-typed.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-assign.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-owner.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-pair-owner.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-borrow.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-moved.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-shadow.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-defer.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-go.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-pair-bind.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-group.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/oncefunc-once.gown"),
            8,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
