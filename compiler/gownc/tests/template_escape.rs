use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn same_package_declarations_link_once_per_import_path_in_both_orders() {
    let src = include_str!("../../../tests/pass/go-template-escape.gown");
    let swapped = src.replace(
        "h \"html/template\"\n\tt \"text/template\"",
        "t \"text/template\"\n\th \"html/template\"",
    );
    assert_ne!(src, swapped);
    for program in [src, &swapped] {
        let ir = emit_llvm(program).unwrap();
        for name in ["html$template", "text$template"] {
            for function in ["HTMLEscape", "JSEscape"] {
                let symbol = format!("define internal void @gown.{name}.{function}(");
                assert_eq!(ir.matches(&symbol).count(), 1, "{symbol}");
            }
        }
    }
}

#[test]
fn html_template_is_distinct_from_its_dependency_and_requires_allocation() {
    let src = "package main\nimport \"html/template\"\nfunc main() { out := template.JSEscapeString(\"x\") }";
    assert!(!gownc::is_local_package_path("html/template"));
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    let e = check_with(
        src,
        Options {
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let conflict = src.replace(
        "import \"html/template\"",
        "import (\"html/template\"; \"text/template\")",
    );
    assert_eq!(check(&conflict).unwrap_err().code, "E101");
    let private = src.replace("template.JSEscapeString", "template.write");
    assert_eq!(check(&private).unwrap_err().code, "E101");
}

#[test]
fn reject_incorrect_template_arguments_and_live_writer_aliases() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tesc-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-borrow.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tesc-bytes.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-dest.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tesc-ht-args.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-html.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-immutable.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-input.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-js-args.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-mixed.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tesc-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tesc-overlap.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tesc-private-html.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tesc-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tesc-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tesc-spread.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tesc-url-args.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-void.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tesc-writer.gown"),
            6,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert!(!e.message.contains('$'), "{}", e.message);
        if src.contains("JSEscapeString(\"a\", \"b\")") {
            assert!(e.message.contains("h.JSEscapeString"), "{}", e.message);
        }
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
