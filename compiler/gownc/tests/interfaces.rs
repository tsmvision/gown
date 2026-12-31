use gownc::{
    check, check_with_packages, emit_llvm, emit_llvm_with_packages, Diagnostic, Options, Package,
};

fn reject(s: &str, code: &str) -> Diagnostic {
    let d = check(s).expect_err(s);
    assert_eq!(emit_llvm(s).unwrap_err(), d);
    assert_eq!(d.code, code, "{s}: {d:?}");
    d
}

#[test]
fn dispatch_projects_a_borrow_without_cloning() {
    let stream = Package {
        path: "demo/stream",
        source: include_str!("../../../examples/local/demo/stream.gown"),
    };
    let example = include_str!("../../../examples/streams.gown");
    let opts = Options::default();
    let ir = emit_llvm_with_packages(example, opts, &[stream]).unwrap();
    assert!(ir.contains("call %buf %iface.method"));
    assert!(ir.contains("call { i64, %error } %iface.method"));
    assert!(ir.contains("%iface.from"));
    // Only the two labels and the scratch buffer need storage.
    assert_eq!(ir.matches("call %buf @string.own(ptr @.literal").count(), 2);
    assert!(ir.contains("alloca [3 x ptr]"));
    let alias = example
        .replace("\"demo/stream\"", "ports \"demo/stream\"")
        .replace("stream.", "ports.");
    assert_eq!(
        ir,
        emit_llvm_with_packages(&alias, opts, &[stream]).unwrap()
    );
    let bad = example.replace(
        "func (t &Tail) Label() &string",
        "func (t &Tail) Label() string",
    );
    let bad = bad.replace("return t.Tag", "return \"bad\"");
    let d = check_with_packages(&bad, opts, &[stream]).unwrap_err();
    assert_eq!(
        emit_llvm_with_packages(&bad, opts, &[stream]).unwrap_err(),
        d
    );
    assert_eq!(d.diagnostic.code, "E102");
    assert!(d.diagnostic.message.contains("Label"));
}

#[test]
fn method_matching_reports_the_first_cause() {
    let missing = reject(
        include_str!("../../../tests/fail/interface-missing.gown"),
        "E102",
    );
    assert!(missing.message.contains("missing method 'Name'"));
    let d = reject(
        include_str!("../../../tests/fail/interface-mode.gown"),
        "E102",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (10, 6));
    let d = reject(
        include_str!("../../../tests/fail/interface-mut.gown"),
        "E203",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (5, 4));
    for (decl, code) in [
        ("type A interface{}", "E102"),
        ("type A interface{ F(); mut F() }", "E101"),
        ("type A interface{ F(n int,n int) }", "E101"),
        ("type A interface{ F(p &string) &string }", "E205"),
        ("type A interface{ F() }; func keep(a A) {}", "E205"),
        ("type A interface{ F() }; type B struct{ A A }", "E205"),
        (
            "type A interface{ F() }; func hide(a &A){go func(){a.F()}()}",
            "E207",
        ),
        ("type A interface{ F() }; func bad(a &A){a.Other()}", "E101"),
    ] {
        reject(&format!("package main\n{decl}\nfunc main(){{}}"), code);
    }
}

#[test]
fn receiver_loans_survive_indirection() {
    let d = reject(
        include_str!("../../../tests/fail/interface-view.gown"),
        "E201",
    );
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (10, 9, 11)
    );
    let d = reject(
        include_str!("../../../tests/fail/interface-escape.gown"),
        "E205",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (9, 8));
    reject(
        include_str!("../../../tests/fail/interface-overlap.gown"),
        "E201",
    );
    reject(
        include_str!("../../../tests/fail/interface-result.gown"),
        "E205",
    );
    reject(
        include_str!("../../../tests/fail/interface-detached.gown"),
        "E207",
    );
    let valid = include_str!("../../../tests/fail/interface-view.gown").replace(
        "c.Text = \"later\"\n    println(old)",
        "println(old)\n    c.Text = \"later\"",
    );
    emit_llvm(&valid).unwrap();
}

#[test]
fn cleanup_and_private_methods_cannot_be_exposed_by_conversion() {
    let src="package main\ntype Dispose interface{ Done() }\n@drop(Done) type Owner struct{ Text string }\nfunc (o &Owner) Done(){}\nfunc invoke(x &Dispose){x.Done()}\nfunc main(){var v Owner; invoke(v)}";
    reject(src, "E206");
    let private = Package {
        path: "demo/private",
        source:
            "package private\ntype Guard interface{ hidden() }\nfunc Use(g &Guard) {g.hidden()}",
    };
    let main="package main\nimport \"demo/private\"\ntype Item struct{}\nfunc (i &Item) hidden(){}\nfunc main(){var i Item; private.Use(i)}";
    let d = check_with_packages(main, Options::default(), &[private]).unwrap_err();
    assert_eq!(d.diagnostic.code, "E102");
    assert!(d.diagnostic.message.contains("private method"));
}

#[test]
fn template_writer_borrows_bytes_and_keeps_shared_dependencies_unique() {
    let src = include_str!("../../../tests/pass/go-template.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir.lines()
            .filter(|l| l.starts_with("define ") && l.contains("@gown.html.EscapeString("))
            .count(),
        1
    );
    let alias = src
        .replace("\"text/template\"", "tpl \"text/template\"")
        .replace("template.", "tpl.");
    assert_eq!(ir, emit_llvm(&alias).unwrap());
    assert!(!gownc::is_local_package_path("text/template"));
    let moved = include_str!("../../../tests/fail/template-moved.gown");
    assert_eq!(reject(moved, "E204").span.line, 8);
    let bad = include_str!("../../../tests/fail/template-writer.gown");
    assert_eq!(reject(bad, "E102").span.line, 12);
    let private = "package main\nimport \"text/template\"\nfunc main() { template.write() }";
    reject(private, "E101");
    let core = Options {
        profile: gownc::Profile::Core,
        ..Options::default()
    };
    let src = "package main\nimport \"text/template\"\nfunc main() {}";
    assert_eq!(gownc::check_with(src, core).unwrap_err().code, "E302");
}
