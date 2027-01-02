use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn wait_registers_before_unlock_and_acquires_before_return() {
    let source = include_str!("../../../tests/pass/go-cond.gown");
    for src in [
        source.to_owned(),
        source
            .replace("\"sync\"", "lib \"sync\"")
            .replace("sync.", "lib."),
    ] {
        let ir = emit_llvm(&src).unwrap();
        let body = ir
            .split_once("define internal void @gown.sync.Cond.Wait(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let register = body.find("store i64 %next, ptr %issued").unwrap();
        let unlock = body.find("call void @gown.sync.condLocker.Unlock").unwrap();
        let observe = body.find("load i64, ptr %notified").unwrap();
        let lock = body.find("call void @gown.sync.condLocker.Lock").unwrap();
        assert!(register < unlock && unlock < observe && observe < lock);
        assert!(ir.contains("call ptr @gown.sync.newLinkedCond("));
        assert!(ir.contains("call ptr @gown.sync.newReadCond("));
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
fn the_condition_and_its_original_lock_have_one_mode() {
    let src = r#"package main
import "sync"
func main() {
    var m sync.Mutex
    c := sync.NewCond(&mut m)
    c.L.Lock()
    c.Signal()
    c.Broadcast()
    m.Unlock()
    m.Lock()
    c.L.Unlock()
}"#;
    emit_llvm(src).unwrap();
    let invalid = src.replace("m.Unlock()", "m.Unlock()\n    c.Wait()");
    let error = check(&invalid).unwrap_err();
    assert_eq!(error.code, "E210");
    assert!(error.message.contains("requires its associated lock"));
    assert_eq!(error, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn escaping_or_borrowing_the_condition_invalidates_private_lock_facts() {
    let src = r#"package main
import "sync"
func acquire(c &mut sync.Cond) { c.L.Lock() }
func main() {
    var m sync.Mutex
    c := sync.NewCond(&mut m)
    acquire(&mut c)
    m.Unlock()
    var n sync.Mutex
    d := sync.NewCond(&mut n)
    ready := make(chan int)
    go func() { d.L.Lock(); ready <- 1 }()
    <-ready
    n.Unlock()
}"#;
    emit_llvm(src).unwrap();
    let a = include_str!("../../../tests/scheduler/cond.gown");
    emit_llvm(a).unwrap();
    assert!(
        !emit_llvm(include_str!("../../../tests/pass/go-locks.gown"))
            .unwrap()
            .contains("@cond.notify")
    );
}

#[test]
fn a_condition_cannot_outlive_an_arbitrary_interface_loan() {
    let src = r#"package main
import "sync"
func attach(l &mut sync.Locker) { c := sync.NewCond(l); c.Signal() }
func main() { var mu sync.Mutex; attach(&mut mu) }"#;
    let e = check(src).unwrap_err();
    assert_eq!(e.code, "E205");
    assert_eq!(e, emit_llvm(src).unwrap_err());
}

#[test]
fn wrong_cond_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/cond-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cond-wrong.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cond-reader.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cond-zero.gown"),
            7,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/cond-no-lock.gown"),
            8,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/cond-wrong-lock.gown"),
            10,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/cond-release.gown"),
            10,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/cond-double.gown"),
            9,
            "E210",
        ),
        (
            include_str!("../../../tests/fail/cond-copy.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/cond-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/cond-shared.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/cond-member.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/cond-field.gown"),
            8,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/cond-args.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cond-call.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/cond-escape.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/cond-address.gown"),
            8,
            "E102",
        ),
        (include_str!("../../../tests/fail/cond-go.gown"), 8, "E207"),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
