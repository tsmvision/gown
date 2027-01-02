use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn tar_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-tar.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "tar.Reader.Next",
        "tar.Writer.WriteHeader",
        "tar.parseHeader",
        "tar.formatHeader",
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
        .replace("\"archive/tar\"", "wirecodec \"archive/tar\"")
        .replace("tar.", "wirecodec.");
    let ir = emit_llvm(&alias).unwrap();
    assert!(!ir.contains("NEXT_RESULT"));
    assert!(ir.contains("@gown.tar.Reader.Next("));
}

#[test]
fn tar_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "archive/tar"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    h := wire.Header{Name: "entry"}
    w := wire.NewWriter(&mut b)
    w.WriteHeader(h)
    h.Name = "changed"
    w.Close()
    r := wire.NewReader(&mut b)
    data[0] = 17
    r.Read(&mut data)
    b.Reset()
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
    assert!(!gownc::is_local_package_path("archive/tar"));
}

#[test]
fn invalid_tar_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tar-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tar-argument.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-call.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/tar-close.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-conflict.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-header-field.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-header-type.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-header-view.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-late.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/tar-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tar-numeric-time.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-overlap.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-reader-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tar-reader-next.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-readonly.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-receiver.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/tar-unbound-writer.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tar-unbound.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tar-view.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-write.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-argument.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-header.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-read.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/tar-writer-view.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tar-wrong.gown"),
            12,
            "E203",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
