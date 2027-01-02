use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn lzw_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-lzw.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "lzw.Writer.Close",
        "lzw.Reader.Read",
        "lzw.decode",
        "lzw.writeCode",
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
        .replace("\"compress/lzw\"", "wirecodec \"compress/lzw\"")
        .replace("lzw.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn lzw_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/lzw"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    w := wire.NewWriter(&mut b, wire.LSB, 2)
    w.Write(data)
    w.Close()
    r := wire.NewReader(&mut b, wire.LSB, 2)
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
    assert!(!gownc::is_local_package_path("compress/lzw"));
}

#[test]
fn invalid_lzw_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/lzw-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-args.gown"),
            14,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/lzw-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-call.gown"),
            12,
            "E206",
        ),
        (include_str!("../../../tests/fail/lzw-ch.gown"), 11, "E205"),
        (
            include_str!("../../../tests/fail/lzw-close.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-forged.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/lzw-kind.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-move.gown"),
            12,
            "E205",
        ),
        (include_str!("../../../tests/fail/lzw-mut.gown"), 13, "E201"),
        (
            include_str!("../../../tests/fail/lzw-not-reader.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/lzw-not-writer.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/lzw-order.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/lzw-readonly.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-return.gown"),
            14,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/lzw-shared-stream.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/lzw-shared.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-sink.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-source.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-stale.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/lzw-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/lzw-transfer.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/lzw-value.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/lzw-width.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/lzw-wrong.gown"),
            12,
            "E203",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
