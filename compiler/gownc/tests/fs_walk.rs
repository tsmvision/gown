use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn the_visitor_borrows_the_resolved_entry_and_releases_it_on_return() {
    let src = r#"package main
import (
    tree "io/fs"
    "embed"
)
func relay(fn tree.WalkDirFunc) error {
    var entry tree.DirEntry
    p := "."
    result := fn(p, entry, nil)
    p = "again"
    moved := entry
    fn(p, moved, tree.ErrNotExist)
    return result
}
func visit(p &string, d &tree.DirEntry, err error) error {
    if d.IsDir() { return tree.SkipDir }
    return err
}
func main() {
    var fsys embed.FS
    relay(visit)
    tree.WalkDir(fsys, ".", visit)
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let public = src.replace("relay", "Relay");
    let api = gownc::doc_files(&[&public], options(Profile::Alloc), &[], None).unwrap();
    assert!(api.contains("fn: synchronous callback"));
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 3));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %error %a0(ptr "));
    assert!(ir.contains("call %error @gown.fs.WalkDir("));
    assert!(!ir.contains("@fopen("));
    for (old, new) in [
        ("fn(p, entry, nil)", "fn(p, entry)"),
        ("fn(p, entry, nil)", "fn(p, p, nil)"),
        ("fn(p, entry, nil)", "fn(p, entry, 1)"),
        ("fn tree.WalkDirFunc", "fn &tree.WalkDirFunc"),
        ("d &tree.DirEntry", "d &tree.FileInfo"),
    ] {
        let bad = src.replace(old, new);
        let diagnostic = check(&bad).unwrap_err();
        assert_eq!(diagnostic.code, "E102", "{bad}");
        assert_eq!(emit_llvm(&bad).unwrap_err(), diagnostic);
    }
}

#[test]
fn reject_invalid_visitors_before_lowering_to_llvm() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/walk-alias.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/walk-arity.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/walk-cleanup.gown"),
            9,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/walk-entry.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/walk-escape.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/walk-foreign.gown"),
            7,
            "E301",
        ),
        (
            include_str!("../../../tests/fail/walk-loan.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/walk-moved.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/walk-path.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/walk-provider.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/walk-receiver.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/walk-result.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/walk-retain.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/walk-sentinel.gown"),
            7,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/walk-task.gown"),
            9,
            "E207",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
