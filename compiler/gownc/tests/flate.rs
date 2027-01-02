use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn flate_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-flate.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "flate.decompressor.Close",
        "flate.decompressor.Read",
        "flate.inflate",
        "flate.dynamic",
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
        .replace("\"compress/flate\"", "wirecodec \"compress/flate\"")
        .replace("flate.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn flate_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/flate"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    r := wire.NewReaderDict(&mut b, data)
    data[0] = 17
    r.Read(&mut data)
    r.Close()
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
    assert!(!gownc::is_local_package_path("compress/flate"));
}

#[test]
fn invalid_flate_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/flate-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/flate-argument.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flate-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flate-call.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/flate-conflict.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-dict-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-dict-loan.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-dict-source.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-method.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flate-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/flate-preset.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flate-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/flate-readonly.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flate-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flate-status.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/flate-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/flate-write.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/flate-wrong.gown"),
            12,
            "E203",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
