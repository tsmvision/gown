use gownc::{
    check, check_with, emit_llvm, emit_llvm_with, emit_llvm_with_packages, Diagnostic, Options,
    Package, Profile,
};

fn rejected(source: &str, code: &str) -> Diagnostic {
    let d = check(source).expect_err(source);
    assert_eq!(d.code, code, "{source}: {d}");
    assert_eq!(emit_llvm(source).unwrap_err(), d);
    d
}

#[test]
fn detached_writer_fails_at_the_go_statement() {
    let app = include_str!("../../../tests/fail/writer-escape.gown");
    let d = rejected(app, "E207");
    assert_eq!((d.span.line, d.span.column), (9, 5));
    assert!(d.message.contains("response writer 'w'"));
    assert_eq!(d.related[0].0.line, 8);
    assert_eq!((d.related[1].0.line, d.related[1].0.column), (9, 23));
    assert!(d.help.unwrap().contains("remove 'go'"));
    check(&app.replace("go io.", "io.")).unwrap();
    rejected(&app.replace("WriteString(w,", "WriteString(r,"), "E102");
    let req = app.replace("io.WriteString(w, \"too late\")", "r.PathValue(\"id\")");
    assert!(rejected(&req, "E207").message.contains("HTTP request 'r'"));
}

#[test]
fn argument_modes_and_loan_origins_drive_escapes() {
    let cases = [
        ("func read(a &int) {}", "n := 1; go read(n)", "n"),
        (
            "func read(a &int) {}",
            "n := 1; alias := &n; go read(alias)",
            "n",
        ),
        (
            "func change(a &mut int) {}",
            "n := 1; go change(&mut n)",
            "n",
        ),
        (
            "func read(a &[]byte) {}",
            "buf := []byte{65}; v := buf[:]; go read(v)",
            "buf",
        ),
        ("func read(a &string) {}", "s := \"x\"; go read(s)", "s"),
        (
            "func read(a &string) {}\nfunc text() string {return \"x\"}",
            "go read(text())",
            "temporary",
        ),
        ("func work(i int, x &int) {}", "n := 2; go work(3, n)", "n"),
    ];
    for (decl, body, origin) in cases {
        let source = format!("package main\n{decl}\nfunc main() {{ {body} }}");
        let d = rejected(&source, "E207");
        assert!(d.message.contains(origin), "{d}");
        check(&source.replace("go ", "")).unwrap();
    }
}

#[test]
fn type_errors_and_missing_runtime_are_distinct_from_borrow_errors() {
    let program = |body: &str| {
        format!(
            r#"package main
func read(s &string) int {{ return len(s) }}
func work(n int) {{}}
func main() {{ s := "abc"; {body} }}"#
        )
    };
    rejected(&program("go read(3)"), "E102");
    rejected(&program("go missing(s)"), "E101");
    rejected(&program("go s"), "E002");
    rejected(&program("t := s; go read(s)"), "E204");
    let ir = emit_llvm(&program("go work(read(s))")).unwrap();
    let main = ir.split("define i32 @main()").nth(1).unwrap();
    assert!(
        main.find("call i64 @gown.read(").unwrap()
            < main.find("call void @task.launch.work(").unwrap()
    );
    rejected(&program("go read(\"static\")"), "E303");
}

#[test]
fn only_launches_link_the_platform_runtime() {
    let src = "package main\nfunc work() {}\nfunc main() {go work(); go work()}";
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.matches("define internal void @task.launch.work(")
            .count(),
        1
    );
    assert!(!ir.contains("@chan."));
    assert_eq!(ir.contains("@CreateThread("), cfg!(windows));
    assert_eq!(ir.contains("@pthread_create("), !cfg!(windows));
    assert!(!emit_llvm(&src.replace("go ", ""))
        .unwrap()
        .contains("@task."));
    for profile in [Profile::Core, Profile::Alloc] {
        let options = Options {
            profile,
            ..Options::default()
        };
        let d = check_with(src, options).unwrap_err();
        assert_eq!(d.code, "E303");
        assert_eq!(emit_llvm_with(src, options).unwrap_err(), d);
    }
    for src in [
        include_str!("../../../examples/worker.gown"),
        include_str!("../../../tests/pass/channel-workers.gown"),
    ] {
        check(src).unwrap();
        assert!(emit_llvm(src).unwrap().contains("call void @task.start("));
    }
}

#[test]
fn package_workers_keep_their_own_function_identity() {
    let lib = Package {
        path: "demo/jobs",
        source: "package jobs\nfunc run(ch chan<- int) {ch <- 42}\nfunc Start(ch chan<- int) {go run(ch)}",
    };
    let src = "package main\nimport \"demo/jobs\"\nfunc run() {}\nfunc main(){ch := make(chan int); go jobs.Start(ch); println(<-ch)}";
    let ir = emit_llvm_with_packages(src, Options::default(), &[lib]).unwrap();
    for name in ["run", "Start"] {
        assert!(ir.contains(&format!("call void @task.launch.local.0.{name}(")));
        assert!(ir.contains(&format!("call void @gown.local.0.{name}(")));
    }
}
