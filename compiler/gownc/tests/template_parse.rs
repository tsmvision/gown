use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn template_execution_and_tree_inspection_share_the_same_parser() {
    let src = include_str!("../../../tests/pass/go-template-parse.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "parse.parseList",
        "parse.action",
        "text$template.compileAction",
    ] {
        let symbol = format!("@gown.{name}(");
        assert_eq!(
            ir.lines()
                .filter(|l| l.starts_with("define ") && l.contains(&symbol))
                .count(),
            1
        );
    }
    let alias = src
        .replace("\"text/template/parse\"", "ast \"text/template/parse\"")
        .replace("parse.", "ast.");
    check(&alias).unwrap();
}

#[test]
fn list_copies_are_owned_and_the_import_requires_allocation() {
    let src = r#"package main
import p "text/template/parse"
func main() {
    t := p.New("example")
    t.Parse("{{.}}", "", "")
    root := &t.Root
    clone := root.CopyList()
    t.Parse("", "", "")
    text := clone.String()
}"#;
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
    assert_eq!(e.code, "E302");
    assert!(!gownc::is_local_package_path("text/template/parse"));
}

#[test]
fn invalid_templates_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tparse-alias.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tparse-args.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tparse-child.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tparse-context.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tparse-copied.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tparse-delims.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tparse-hidden.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tparse-mode.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tparse-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tparse-mutable.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tparse-nodes.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tparse-overwrite.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tparse-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tparse-readonly.gown"),
            7,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tparse-shared.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tparse-type.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tparse-value.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tparse-wrong.gown"),
            7,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
