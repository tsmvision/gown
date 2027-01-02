use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn zip_uses_one_checked_inflater_and_keeps_state_private() {
    let src = include_str!("../../../tests/pass/go-zip.gown");
    let alias = src
        .replace("\"archive/zip\"", "z \"archive/zip\"")
        .replace("zip.", "z.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "zip.NewReader",
            "zip.readFile",
            "zip.directory64",
            "flate.inflate",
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
fn zip_reads_in_alloc_and_opens_paths_in_std() {
    let src = r#"package main
import (
    "archive/zip"
    "bytes"
)
func main() {
    p := []byte{0}
    src := bytes.NewReader(p)
    r, err := zip.NewReader(src, 1)
    p[0] = 2
    r.Open("item")
}"#;
    let alloc = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(src, alloc).unwrap();
    let file = r#"package main
import "archive/zip"
func main() {
    rc, err := zip.OpenReader("items.zip")
    rc.Close()
}"#;
    check(file).unwrap();
    assert_eq!(check_with(file, alloc).unwrap_err().code, "E101");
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
    assert!(!gownc::is_local_package_path("archive/zip"));
}

#[test]
fn an_owned_zip_member_can_transfer_to_a_worker() {
    let src = r#"package main
import "archive/zip"
func main() {
    p := []byte{0}
    var f zip.File
    m, err := f.Open()
    go func() { m.Read(&mut p) }()
}"#;
    check(src).unwrap();
    let moved = src.replace("}()", "}()\n    m.Close()");
    let err = check(&moved).unwrap_err();
    assert_eq!(err.code, "E204");
    assert_eq!(err, emit_llvm(&moved).unwrap_err());
}

#[test]
fn wrong_zip_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/zip-arity.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-source.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-size.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-bad-constructor.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-hidden.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-raw-state.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-raw-inflate.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-fields.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-data.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-valid.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-position.gown"),
            16,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/zip-write.gown"),
            16,
            "E101",
        ),
        (include_str!("../../../tests/fail/zip-mut.gown"), 16, "E203"),
        (
            include_str!("../../../tests/fail/zip-readonly.gown"),
            17,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/zip-conflict.gown"),
            17,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zip-output-view.gown"),
            17,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zip-move.gown"),
            17,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/zip-reader-move.gown"),
            16,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/zip-archive-borrow.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/zip-lookup.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-task.gown"),
            17,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/zip-bad-header.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-offset.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-read-arg.gown"),
            16,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/zip-method.gown"),
            16,
            "E101",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
