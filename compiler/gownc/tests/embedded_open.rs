use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn open_files_are_owned_and_cursor_changes_require_exclusive_access() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/eopen-alias.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/eopen-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-buffer.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/eopen-bytes.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-dir.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-file.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-move.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/eopen-name.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-private.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/eopen-read-at.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/eopen-read.gown"),
            6,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/eopen-shared.gown"),
            6,
            "E203",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn files_project_to_borrowed_interfaces_in_alloc() {
    let src = r#"package main
import (
    assets "embed"
    "io"
    paths "io/fs"
)
func read(r &mut io.ReadSeekCloser) {
    buf := make([]byte, 3)
    r.Seek(0, io.SeekStart)
    r.Read(&mut buf)
    r.Close()
}
func list(d &mut paths.ReadDirFile) {
    entries, err := d.ReadDir(-1)
    if err == nil && len(entries) > 0 { return }
}
func main() {
    var files assets.FS
    f, err := files.Open(".")
    if err != nil { return }
    info, status := f.Stat()
    if status != nil { return }
    if info.IsDir() { list(&mut f) } else { read(&mut f) }
    paths.ReadDir(files, ".")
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
    assert!(ir.contains("@gown.embed.batch("));
    assert!(!ir.contains("@fopen("));
}
