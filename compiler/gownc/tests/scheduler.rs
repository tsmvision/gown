use gownc::{check_with, emit_llvm_with, Options};

fn pool() -> Options {
    Options {
        pool_tasks: true,
        ..Options::default()
    }
}

#[test]
fn only_pooled_launches_need_the_scheduler() {
    let main = "package main\nfunc main(){ ch := make(chan int,1); ch <- 1; println(<-ch) }";
    assert!(!emit_llvm_with(main, pool())
        .unwrap()
        .contains("@gown_task_"));
    let src = include_str!("../../../examples/worker.gown");
    let native = emit_llvm_with(src, Options::default()).unwrap();
    assert!(native.contains("@task.start"));
    assert!(!native.contains("@gown_task_"));
    let ir = emit_llvm_with(src, pool()).unwrap();
    assert!(ir.contains("call void @gown_task_submit(ptr @task.entry.worker, ptr %p, i32 0)"));
    assert!(!ir.contains("@task.start"));
    assert!(ir.contains("call ptr @gown_task_prepare"));
    assert!(ir.contains("call void @gown_task_ready"));
    assert!(ir.contains("call void @gown_task_notify"));
    assert!(ir.contains("call void @gown_task_suspend"));
}

#[test]
fn foreign_calls_propagate_through_helpers_but_launches_are_independent() {
    let src = r#"package main
extern "C" { func sleep_here() }
func nested() { sleep_here() }
func blocking() { nested() }
func worker() { go blocking() }
func main() { go worker() }"#;
    let ir = emit_llvm_with(src, pool()).unwrap();
    assert!(ir.contains("@gown_task_submit(ptr @task.entry.blocking, ptr %p, i32 1)"));
    assert!(ir.contains("@gown_task_submit(ptr @task.entry.worker, ptr %p, i32 0)"));
}

#[test]
fn scheduling_cannot_bypass_checks_or_redefine_hooks() {
    let collision = "package main\nextern \"C\" { func gown_task_prepare() }\nfunc main() {}";
    let moved = include_str!("../../../tests/fail/channel-moved.gown");
    for (src, code) in [(collision, "E301"), (moved, "E204")] {
        let err = check_with(src, pool()).unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err, emit_llvm_with(src, pool()).unwrap_err());
    }
}
