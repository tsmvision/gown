use gownc::{check, emit_llvm};

#[test]
fn localize_checks_inputs_and_rejects_calls_to_private_adapters() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/localize-hidden.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/localize-invalid.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/localize-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/localize-rhs.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/localize-word.gown"),
            6,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn host_paths_are_lexical_and_do_not_require_file_io() {
    use gownc::{check_with, Options, Profile};
    let src = r#"package main
import fp "path/filepath"
import fs "io/fs"
func main() {
    path := "examples/demo"
    if fs.ValidPath(path) {
        name, err := fp.Localize(path)
        if err == nil { fp.IsLocal(name) }
    }
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.filepath.Localize("));
    assert!(ir.contains("@gown.filepath.IsLocal("));
    assert_eq!(ir.contains("@RtlIsDosDeviceName_U("), cfg!(windows));
    assert_eq!(ir.contains("/DEFAULTLIB:ntdll.lib"), cfg!(windows));
    assert!(!ir.contains("@fopen("));
}

#[test]
fn native_device_symbol_is_reserved_only_while_in_use() {
    let src = r#"package main
import "path/filepath"
extern "C" { func RtlIsDosDeviceName_U(x int) int }
func main() {}"#;
    check(&src.replace("import \"path/filepath\"", "")).unwrap();
    if cfg!(windows) {
        let error = check(src).unwrap_err();
        assert_eq!(error.code, "E301");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    } else {
        check(src).unwrap();
    }
}
