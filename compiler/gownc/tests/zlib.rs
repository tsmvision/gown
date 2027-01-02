use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn zlib_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-zlib.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "zlib.Writer.Close",
        "zlib.reader.Read",
        "flate.writeTokens",
        "flate.inflate",
        "zlib.readHeader",
        "zlib.trailer",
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
        .replace("\"compress/zlib\"", "wirecodec \"compress/zlib\"")
        .replace("zlib.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn zlib_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/zlib"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    w, err := wire.NewWriterLevelDict(&mut b, wire.BestSpeed, data)
    if err != nil { return }
    data[0] = 17
    w.Write(data)
    w.Flush()
    w.Close()
    data[0] = 1
    r, problem := wire.NewReaderDict(&mut b, data)
    if problem != nil { return }
    data[0] = 2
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
    assert!(!gownc::is_local_package_path("compress/zlib"));
}

#[test]
fn invalid_zlib_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/zlib-access.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-default.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-digest.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-header.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-dict-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-dict-loan.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-dict-source.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-preset.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-status.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-write.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-read-wrong.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-dict-alias.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-dict-loan.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-dict-sink.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-flush.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-level.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-parameter.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-read.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-status.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zlib-write-task.gown"),
            12,
            "E207",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
