use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn deflate_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-deflate.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "flate.Writer.Close",
        "flate.writeTokens",
        "flate.findMatch",
        "flate.dynamicHead",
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
fn deflate_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/flate"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    w, err := wire.NewWriterDict(&mut b, wire.BestSpeed, data)
    if err != nil { return }
    data[0] = 17
    w.Write(data)
    w.Flush()
    w.Close()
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
fn invalid_deflate_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/deflate-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/deflate-argument.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-call.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/deflate-conflict.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-dict-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-dict-loan.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-dict-sink.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-flush.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-level.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-method.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/deflate-preset.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/deflate-read.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/deflate-readonly.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/deflate-status.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflate-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/deflate-wrong.gown"),
            12,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
