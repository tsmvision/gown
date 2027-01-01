use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn filesystem_providers_lend_names_and_return_owned_metadata() {
    let src = r#"package main
import (
    files "io/fs"
    bundle "embed"
)
func lookup(d &files.StatFS, p &string) files.FileInfo {
    info, err := files.Stat(d, p)
    return info
}
func read(d &files.ReadLinkFS, p &string) string {
    files.Lstat(d, p)
    target, err := files.ReadLink(d, p)
    return target
}
func main() {
    var fsys bundle.FS
    p := "."
    info := lookup(fsys, p)
    target := read(fsys, p)
    other := fsys
    p = "changed"
    files.Stat(other, target)
    info.Name()
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 3));
    let ir = emit_llvm(src).unwrap();
    for op in ["Stat", "Lstat", "ReadLink"] {
        assert!(ir.contains(&format!("@gown.fs.{op}(")));
    }
    assert!(ir.contains("@gown.embed.statFile("));
    assert!(!ir.contains("@fopen("));
}

#[test]
fn metadata_and_link_errors_precede_native_output() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/fstat-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fstat-borrow.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/fstat-count.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fstat-file.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fstat-info.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fstat-link.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fstat-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fstat-pattern.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fstat-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/fstat-target.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/fstat-type.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fstat-unique.gown"),
            9,
            "E201",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
