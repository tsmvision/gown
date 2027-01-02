use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn range_copies_under_the_gate_and_releases_it_before_user_code() {
    let source = include_str!("../../../tests/pass/go-syncmap.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "lib \"sync\"")
            .replace("sync.", "lib."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        let body = ir
            .split_once("define internal %buf @gown.sync.mapSnapshot(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let acquire = body.find("call void @sync.gate(").unwrap();
        let copy = body.find("call %buf @gown.maps.Clone(").unwrap();
        let release = body.find("call void @sync.ungate(").unwrap();
        assert!(acquire < copy && copy < release);
        assert!(ir.contains("call void @sync.map.release("));
        assert!(ir.contains("call %buf @gown.sync.mapSnapshot("));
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
fn named_visitor_and_borrowed_load_coexist_with_other_maps() {
    let src = r#"package main
import "sync"
func read(m &sync.Map) int {
    v, ok := m.Load(7)
    if ok { return v }
    return 0
}
func visit(k int, v int) bool { return k == v }
func main() {
    var m sync.Map
    other := make(map[string]int)
    other["a"] = 42
    m.Store(7, other["a"])
    m.Range(visit)
    println(read(&m))
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.matches("define internal %buf @gown.maps.Clone(").count(),
        1
    );
    let invalid = src.replace("v, ok := m.Load(7)", "m.Delete(7)\n    v, ok := m.Load(7)");
    let err = check(&invalid).unwrap_err();
    assert_eq!(err.code, "E203");
    assert_eq!(err, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn worker_captures_retain_map_state_and_range_can_reenter_it() {
    let ir = emit_llvm(include_str!("../../../tests/scheduler/syncmap.gown")).unwrap();
    assert!(ir.matches("call %buf @gown.sync.mapSnapshot(").count() >= 2);
    assert!(ir.contains("call ptr @gown.sync.share("));
    assert!(!emit_llvm(include_str!("../../../tests/pass/go-cond.gown"))
        .unwrap()
        .contains("@sync.map.change"));
}

#[test]
fn wrong_syncmap_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/syncmap-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-value.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-key.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-cas.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-cmp.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-result.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-single.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/syncmap-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/syncmap-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/syncmap-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/syncmap-callback.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-void.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-missing.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/syncmap-defer.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/syncmap-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/syncmap-escape.gown"),
            8,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/syncmap-go.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/syncmap-reader.gown"),
            9,
            "E202",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
