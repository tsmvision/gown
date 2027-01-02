use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn zip_writers_use_the_checked_compressor_once() {
    let src = include_str!("../../../tests/pass/go-zip-writer.gown");
    let alias = src
        .replace("\"archive/zip\"", "archive \"archive/zip\"")
        .replace("zip.", "archive.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "zip.initWriter",
            "zip.createHeader",
            "zip.releaseWriter",
            "zip.entry.Write",
            "flate.initWriter",
            "flate.write",
            "flate.finish",
        ] {
            let symbol = format!("@gown.{name}(");
            assert_eq!(
                ir.lines()
                    .filter(|line| line.starts_with("define ") && line.contains(&symbol))
                    .count(),
                1,
                "{name}"
            );
        }
    }
}

#[test]
fn zip_entry_borrows_only_the_writer_until_its_last_use() {
    let src = r#"package main
import (
    "archive/zip"
    "bytes"
    "io"
)
func main() {
    var dst bytes.Buffer
    w := zip.NewWriter(&mut dst)
    name := "one"
    m, issue := w.Create(name)
    name = "two"
    io.WriteString(&mut m, name)
    _, err := w.Create(name)
    w.Close()
    dst.Reset()
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(
        check_with(
            src,
            Options {
                profile: Profile::Core,
                ..Options::default()
            }
        )
        .unwrap_err()
        .code,
        "E302"
    );
    let overlap = src.replace("w.Close()", "w.Close()\n    io.WriteString(&mut m, name)");
    let err = check(&overlap).unwrap_err();
    assert_eq!(err.code, "E201");
    assert!(!err.related.is_empty());
    assert_eq!(err, emit_llvm(&overlap).unwrap_err());
}

#[test]
fn wrong_zip_writer_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/zipw-alias.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-reuse.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-close.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-flush.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-conflict.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-defer.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-defer-entry.gown"),
            11,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/zipw-copy.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zipw-copy-entry.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-arity.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-close.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-payload.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-header-move.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/zipw-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zipw-raw-flate.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zipw-hidden.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zipw-wrong-name.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-bad-offset.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-bad-comment.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-bad-header.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-bad-writer.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zipw-worker.gown"),
            9,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-worker.gown"),
            11,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-escape.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-underlying.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-entry-conflict.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zipw-zero.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zipw-return.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/zipw-write.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zipw-readonly.gown"),
            8,
            "E203",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
