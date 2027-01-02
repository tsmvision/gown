use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn pooled_buffers_move_in_both_directions_and_factories_run_unlocked() {
    let src = include_str!("../../../tests/pass/go-pool.gown");
    for source in [
        src.to_owned(),
        src.replace("\"sync\"", "lib \"sync\"")
            .replace("sync.", "lib."),
    ] {
        let ir = emit_llvm(&source).unwrap();
        let body = ir
            .split_once("define internal %buf @sync.pool.get(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let lookup = body.find("%fn = load ptr, ptr %factory").unwrap();
        let unlock = body.rfind("call void @sync.ungate(").unwrap();
        let invoke = body.find("call %buf %fn()").unwrap();
        assert!(lookup < unlock && unlock < invoke);
        assert!(body.contains("store %buf zeroinitializer, ptr %cell"));
        assert!(ir.contains("call void @sync.pool.release("));
    }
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
fn factory_knowledge_follows_private_initialization_and_ends_at_mutable_helpers() {
    let src = r#"package main
import "sync"
func fresh() []byte { return []byte{42} }
func set(p &mut sync.Pool) { p.New=fresh }
func main() {
    var p sync.Pool
    set(&mut p)
    a := p.New()
    p.Put(a)
    q := sync.Pool{New: func() []byte { return make([]byte, 0, 4) }}
    b := q.New()
    q.Put(b)
    c := q.Get()
    println(cap(c))
}"#;
    emit_llvm(src).unwrap();
    let invalid = src.replace("set(&mut p)", "p.Put(nil)");
    let e = check(&invalid).unwrap_err();
    assert_eq!(e.code, "E210");
    assert!(e.message.contains("factory"));
    assert_eq!(e, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn a_shared_pool_is_retained_but_unrelated_programs_omit_the_cache() {
    let ir = emit_llvm(include_str!("../../../tests/scheduler/pool.gown")).unwrap();
    assert!(ir.contains("call ptr @gown.sync.share("));
    assert!(ir.contains("call void @gown.sync.poolSet("));
    assert!(ir.contains("call void @sync.pool.release("));
    assert!(
        !emit_llvm(include_str!("../../../tests/pass/go-syncmap.gown"))
            .unwrap()
            .contains("@sync.pool.get(")
    );
}

#[test]
fn wrong_pool_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/pool-copy.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/pool-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pool-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pool-shared.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/pool-read.gown"),
            8,
            "E203",
        ),
        (include_str!("../../../tests/fail/pool-esc.gown"), 8, "E207"),
        (
            include_str!("../../../tests/fail/pool-twice.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/pool-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/pool-loan.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pool-input.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-kind.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-view.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/pool-count.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-missing.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-factory.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-empty.gown"),
            7,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/pool-clear.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/pool-after.gown"),
            9,
            "E210",
        ),
        (include_str!("../../../tests/fail/pool-arg.gown"), 7, "E102"),
        (
            include_str!("../../../tests/fail/pool-capture.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/pool-type.gown"),
            7,
            "E102",
        ),
        (include_str!("../../../tests/fail/pool-use.gown"), 7, "E102"),
        (
            include_str!("../../../tests/fail/pool-method.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-task.gown"),
            7,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/pool-rename.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/pool-fields.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pool-field.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/pool-literal.gown"),
            6,
            "E102",
        ),
        (include_str!("../../../tests/fail/pool-nil.gown"), 7, "E210"),
        (
            include_str!("../../../tests/fail/pool-blank.gown"),
            7,
            "E210",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
