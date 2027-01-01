use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn directory_patterns_use_borrowed_inputs_and_owned_results() {
    let src = r#"package main
import (
    vfs "io/fs"
    assets "embed"
)
func names(d &vfs.ReadDirFS, p &string) []string {
    result, err := vfs.Glob(d, p)
    return result
}
func main() {
    var files assets.FS
    p := "*"
    found := names(files, p)
    other := files
    p = "*.txt"
    vfs.Glob(other, p)
    if len(found) > 0 { vfs.Glob(other, found[0]) }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 3));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.fs.Glob("));
    assert!(ir.contains("@gown.path.Match("));
    assert!(!ir.contains("@fopen("));
}

#[test]
fn bad_glob_providers_patterns_and_moves_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/glob-alias.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/glob-amount.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/glob-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/glob-handle.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/glob-item.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/glob-kind.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/glob-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/glob-pattern.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/glob-private.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/glob-result.gown"),
            10,
            "E204",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
