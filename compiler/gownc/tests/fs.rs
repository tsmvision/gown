use gownc::{check, emit_llvm};

#[test]
fn paths_require_live_text_and_modes_require_one_word() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/fs-argument.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/fs-hidden.gown"),
            5,
            "E101",
        ),
        (include_str!("../../../tests/fail/fs-host.gown"), 5, "E102"),
        (include_str!("../../../tests/fail/fs-moved.gown"), 7, "E204"),
        (include_str!("../../../tests/fail/fs-type.gown"), 6, "E102"),
        (include_str!("../../../tests/fail/fs-word.gown"), 5, "E102"),
        (include_str!("../../../tests/fail/fs-zero.gown"), 10, "E105"),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn modes_and_paths_compile_without_host_access() {
    use gownc::{check_with, Options, Profile};
    assert!(gownc::standard_packages().any(|path| path == "io/fs"));
    assert!(!gownc::is_local_package_path("io/fs"));
    let src = r#"package main
import vfs "io/fs"
func main() {
    var mode vfs.FileMode
    mode = vfs.FileMode(vfs.ModeNamedPipe | 420)
    if vfs.ValidPath(mode.String()) { mode.Perm() }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.fs.FileMode(i32"));
    assert!(ir.contains("@gown.fs.ValidPath(ptr"));
}

#[test]
fn mode_diagnostics_use_the_callers_receiver_name() {
    let src = include_str!("../../../tests/fail/fs-argument.gown");
    let error = check(src).unwrap_err();
    assert!(error.message.contains("'m.Perm' expects 0 arguments"));
    assert!(!error.message.contains("method."));
}
