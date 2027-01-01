use gownc::{check, emit_llvm};

#[test]
fn stream_errors_are_typed_read_only_package_values() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/stream-err-unknown.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/stream-err-wrong.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/stream-err-fs.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/stream-err-call.gown"),
            5,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/stream-err-write.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/stream-err-assign.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/stream-err-text.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/stream-err-private.gown"),
            5,
            "E101",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn aliased_sentinels_have_one_identity_through_bundled_packages() {
    let src = include_str!("../../../tests/pass/go-stream-errors.gown");
    let ir = emit_llvm(src).unwrap();
    for symbol in [
        "bufio.ErrTooLong",
        "io.ErrNoProgress",
        "bufio.ErrBadReadCount",
    ] {
        assert_eq!(
            ir.matches(&format!("define internal %error @gown.internal.{symbol}("))
                .count(),
            1
        );
    }
    let alias = src
        .replace("stream \"bufio\"", "tokens \"bufio\"")
        .replace("stream.", "tokens.")
        .replace("fs \"io/fs\"", "files \"io/fs\"")
        .replace("fs.", "files.");
    assert_eq!(emit_llvm(&alias).unwrap(), ir);
}

#[test]
fn file_status_is_available_without_host_file_access() {
    use gownc::{emit_llvm_with, Options, Profile};
    let src = r#"package main
import ("io/fs"; "errors")
func closed(e error) bool { return errors.Is(e, fs.ErrClosed) }
func main() {}"#;
    let ir = emit_llvm_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(ir.contains("@.file_closed"));
    assert!(!ir.contains("@fopen("));
    for e in [
        "ErrClosed",
        "ErrPermission",
        "ErrInvalid",
        "ErrNotExist",
        "ErrExist",
    ] {
        let bad = src.replace("func main() {}", &format!("func main() {{ fs.{e} = nil }}"));
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, "E202");
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}
