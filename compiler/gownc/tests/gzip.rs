use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn gzip_methods_call_the_checked_implementation_once() {
    let src = include_str!("../../../tests/pass/go-gzip.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "gzip.Writer.Close",
        "gzip.Reader.Read",
        "flate.writeTokens",
        "flate.inflate",
        "gzip.readHeader",
        "gzip.trailer",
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
        .replace("\"compress/gzip\"", "wirecodec \"compress/gzip\"")
        .replace("gzip.", "wirecodec.");
    check(&alias).unwrap();
}

#[test]
fn gzip_imports_require_allocation_and_end_loans_at_last_use() {
    let src = r#"package main
import (
    "bytes"
    wire "compress/gzip"
)
func main() {
    var b bytes.Buffer
    data := []byte{1,2}
    w, err := wire.NewWriterLevel(&mut b, wire.BestSpeed)
    if err != nil { return }
    data[0] = 17
    w.Write(data)
    w.Flush()
    w.Close()
    data[0] = 1
    r, problem := wire.NewReader(&mut b)
    if problem != nil { return }
    r.Multistream(false)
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
    assert!(!gownc::is_local_package_path("compress/gzip"));
}

#[test]
fn all_framings_share_one_workspace_definition_and_keep_private_reset() {
    let src = r#"package main
import (
    "bytes"
    "compress/flate"
    "compress/gzip"
    "compress/zlib"
)
func main() {
    var b bytes.Buffer
    f, _ := flate.NewWriter(&mut b, flate.BestSpeed)
    f.Close()
    g := gzip.NewWriter(&mut b)
    g.Close()
    z := zlib.NewWriter(&mut b)
    z.Close()
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("%compressed.stream = type").count(), 1);
    assert_eq!(
        ir.matches("define internal { %compressed.stream, %error } @compressed.wrap(")
            .count(),
        1
    );
    for pkg in ["gzip", "zlib", "flate"] {
        let symbol = format!("@gown.{pkg}.Writer.Close(");
        assert_eq!(
            ir.lines()
                .filter(|line| line.starts_with("define ") && line.contains(&symbol))
                .count(),
            1
        );
    }
    let hidden = src.replace(
        "z.Close()",
        "z.Close()\n    var s []int\n    flate.resetReader(&mut s)",
    );
    assert_eq!(check(&hidden).unwrap_err().code, "E101");
    assert!(emit_llvm(&hidden).is_err());
}

#[test]
fn invalid_gzip_calls_and_loans_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/gzip-access.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-default.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-deferred.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/gzip-multi-count.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-multi-readonly.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gzip-multi-sink.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-multi-type.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-multi-writer.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-alias.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-reborrow.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-status.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-task.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-write.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-read-wrong.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gzip-sink-change.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-unbound-writer.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gzip-unbound.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-deferred.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-endpoint.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-flush.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-level.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-move.gown"),
            12,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-parameter.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-read.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-status.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gzip-write-task.gown"),
            12,
            "E207",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
