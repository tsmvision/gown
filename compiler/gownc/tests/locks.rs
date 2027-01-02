use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn locks_accept_borrowed_interfaces_and_retained_readers() {
    let source = include_str!("../../../tests/pass/go-locks.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "guard \"sync\"")
            .replace("sync.", "guard."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        for symbol in [
            "call ptr @gown.sync.RWMutex.RLocker(",
            "call void @gown.sync.rlocker.Lock(",
            "call void @gown.sync.rlocker.Unlock(",
            "call void @sync.release(",
        ] {
            assert!(ir.contains(symbol), "{symbol}");
        }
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
fn sharing_or_calling_helpers_forgets_private_lock_modes() {
    emit_llvm(include_str!("../../../tests/scheduler/locks.gown")).unwrap();
    let src = r#"package main
import "sync"
func acquire(lock &mut sync.Locker) { lock.Lock() }
func release(m &mut sync.Mutex) { m.Unlock() }
func main() {
    var m sync.Mutex
    acquire(&mut m)
    m.Unlock()
    var n sync.Mutex
    n.Lock()
    release(&mut n)
    n.Lock()
    n.Unlock()
    var rw sync.RWMutex
    reader := rw.RLocker()
    reader.Lock()
    rw.RUnlock()
    if rw.TryLock() { rw.Unlock() }
}"#;
    emit_llvm(src).unwrap();
}

#[test]
fn only_matching_modes_survive_a_control_flow_join() {
    let src = r#"package main
import "sync"
func choose(flag bool) {
    var rw sync.RWMutex
    if flag { rw.RLock() } else { rw.Lock() }
    if flag { rw.RUnlock() } else { rw.Unlock() }
}
func main() { choose(true) }"#;
    emit_llvm(src).unwrap();
    let invalid = src.replace("rw.Lock()", "rw.RLock()");
    let e = check(&invalid).unwrap_err();
    assert_eq!(e.code, "E210");
    assert!(e.message.contains("requires a held exclusive lock"));
    assert_eq!(e, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn wrong_locks_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/locks-unlocked.gown"),
            8,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-double.gown"),
            10,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-reenter.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-read.gown"),
            8,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-upgrade.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-writer.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-wrong.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-copy.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/locks-reader.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/locks-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/locks-downgrade.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-deferred.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/locks-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/locks-borrow.gown"),
            9,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
