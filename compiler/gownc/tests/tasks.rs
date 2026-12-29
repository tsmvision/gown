use gownc::{check, emit_llvm, Diagnostic};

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
    rejected(&program("go work(read(s))"), "E303");
    rejected(&program("go read(\"static\")"), "E303");
}
