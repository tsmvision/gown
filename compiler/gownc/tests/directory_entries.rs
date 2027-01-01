use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn entry_types_moves_and_borrows_fail_before_ir() {
    for (src, line, code) in [
        (include_str!("../../../tests/fail/edir-arg.gown"), 5, "E102"),
        (
            include_str!("../../../tests/fail/edir-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/edir-borrow.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/edir-field.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/edir-kind.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/edir-moved.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/edir-opaque.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/edir-return.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/edir-shared.gown"),
            10,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/edir-size.gown"),
            5,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn entry_metadata_is_available_in_alloc_without_host_files() {
    let src = r#"package main
import (
    "embed"
    vfs "io/fs"
)
func main() {
    var files embed.FS
    entries, err := files.ReadDir(".")
    if err != nil { return }
    for _, entry := range entries {
        info, e := entry.Info()
        if e == nil {
            other := vfs.FileInfoToDirEntry(info)
            if entry.Name() != other.Name() { return }
        }
    }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    assert_eq!(
        check_with(src, options(Profile::Core)).unwrap_err().code,
        "E302"
    );
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.embed.readDir("));
    assert!(!ir.contains("@fopen("));
}
