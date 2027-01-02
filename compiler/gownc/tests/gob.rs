use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn checked_gob_calls_preserve_the_private_stream_boundary() {
    let src = include_str!("../../../tests/pass/go-gob.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "gob.Encoder.EncodeFloat32",
        "gob.Decoder.DecodeString",
        "gob.message",
        "gob.encodeBytes",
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
        .replace("\"encoding/gob\"", "wirecodec \"encoding/gob\"")
        .replace("gob.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn gob_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "encoding/gob"
)
func main() {
    var b bytes.Buffer
    text := "before"
    enc := wire.NewEncoder(&mut b)
    enc.Encode(text)
    dec := wire.NewDecoder(&mut b)
    dec.Decode(&mut text)
    b.Reset()
    b.WriteString(text)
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
    assert!(!gownc::is_local_package_path("encoding/gob"));
}

#[test]
fn invalid_gob_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/gob-address.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gob-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gob-args.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-arity.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-bypass.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-bytes.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gob-channel.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gob-dest.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gob-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gob-forged.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gob-immutable.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-live.gown"),
            13,
            "E201",
        ),
        (include_str!("../../../tests/fail/gob-map.gown"), 13, "E102"),
        (
            include_str!("../../../tests/fail/gob-method.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gob-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gob-owner.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gob-parameter.gown"),
            14,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gob-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gob-reader.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-readonly.gown"),
            17,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gob-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gob-replace.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-return.gown"),
            14,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gob-shared.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-slice.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-stream.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-struct.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/gob-temp.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-unbound.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gob-value.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gob-writer.gown"),
            11,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
