use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn bzip2_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-bzip2.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "bzip2.reader.Read",
        "bzip2.inverse",
        "bzip2.split",
        "bzip2.StructuralError.Error",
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
        .replace("\"compress/bzip2\"", "wirecodec \"compress/bzip2\"")
        .replace("bzip2.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn bzip2_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/bzip2"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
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
    assert!(!gownc::is_local_package_path("compress/bzip2"));
}

#[test]
fn invalid_bzip2_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/bz2-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/bz2-argument.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-assign.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-bad-method.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-call.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/bz2-close.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-conflict.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bz2-constructor.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bz2-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/bz2-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-readonly.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bz2-receiver.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-status-code.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/bz2-status.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/bz2-unbound.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-view.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/bz2-write.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/bz2-wrong.gown"),
            12,
            "E203",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
