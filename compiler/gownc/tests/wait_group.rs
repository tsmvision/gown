use gownc::{check, check_with, emit_llvm, emit_llvm_with, Diagnostic, Options, Profile};

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn wait_runs_after_cleanup_and_can_be_reused() {
    for src in [
        include_str!("../../../examples/wait-group.gown"),
        include_str!("../../../tests/group.gown"),
    ] {
        check(src).unwrap();
        let ir = emit_llvm(src).unwrap();
        assert!(ir.contains("call ptr @gown.sync.begin("));
        assert!(ir.contains("call void @gown.sync.WaitGroup.Wait("));
        assert!(ir.contains("call void @group.release("));
    }
    let src = r#"package main
import s "sync"
func job() {}
func launch(g &mut s.WaitGroup) { g.Go(job) }
func main() {
    var g s.WaitGroup
    launch(&mut g)
    g.Wait()
    g.Wait()
}"#;
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(!ir.contains("@chan.make("));
    reject(&src.replace("g &mut s.WaitGroup", "g &s.WaitGroup"), "E202");
    reject(&src.replace("func job()", "func job(n int)"), "E102");
    reject(
        &src.replace("func job() {}", "func job() int {return 1}"),
        "E102",
    );
    reject(&src.replace("g.Go(job)", "g.Go()"), "E102");
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        let err = check_with(src, opts).unwrap_err();
        assert_eq!(err.code, "E302");
        assert_eq!(emit_llvm_with(src, opts).unwrap_err(), err);
    }
}

#[test]
fn waiting_is_not_a_scoped_borrow() {
    let d = reject(
        include_str!("../../../tests/fail/group-writer.gown"),
        "E207",
    );
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (11, 9, 12)
    );
    assert!(d.message.contains("response writer"));
    let d = reject(include_str!("../../../tests/fail/group-copy.gown"), "E205");
    assert_eq!(d.span.line, 8);
    let d = reject("package main\nimport \"sync\"\nfunc main(){ var g sync.WaitGroup; data := []byte{42}; g.Go(func(){ println(data[0]) }); g.Wait(); println(data[0]) }", "E204");
    assert!(d.message.contains("data"));
}
