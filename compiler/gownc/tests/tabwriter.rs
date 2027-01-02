use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn writer_borrows_the_sink_and_satisfies_io_writer() {
    let src = include_str!("../../../tests/pass/go-tabwriter.gown");
    let ir = emit_llvm(src).unwrap();
    for function in [
        "NewWriter",
        "Writer.Write",
        "Writer.Flush",
        "format",
        "measure",
    ] {
        assert!(ir.contains(&format!("@gown.tabwriter.{function}(")));
    }
    let aliased = src
        .replace("\"text/tabwriter\"", "tabs \"text/tabwriter\"")
        .replace("tabwriter.", "tabs.");
    check(&aliased).unwrap();
}

#[test]
fn tabwriter_is_an_allocating_import_and_flush_ends_its_loan() {
    let src = r#"package main
import ("bytes"; tw "text/tabwriter")
func main() {
    var dst bytes.Buffer
    w := tw.NewWriter(&mut dst, 0, 8, 1, 32, tw.Debug)
    data := []byte{65, 9, 66}
    w.Write(data)
    data[0] = 67
    w.Flush()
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
    let e = check_with(
        src,
        Options {
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap_err();
    assert_eq!(e.code, "E302");
    assert!(!gownc::is_local_package_path("text/tabwriter"));
}

#[test]
fn aliases_moves_wrong_arity_and_private_helpers_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tabw-access.gown"),
            10,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tabw-alias.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tabw-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tabw-badarg.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tabw-declare.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tabw-defer.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tabw-double.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tabw-escape.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tabw-exclusive.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tabw-field.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tabw-flags.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/tabw-flush.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tabw-hidden.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tabw-limit.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/tabw-move.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tabw-negative.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/tabw-padbyte.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/tabw-padding.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/tabw-share.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tabw-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tabw-store.gown"),
            7,
            "E205",
        ),
        (include_str!("../../../tests/fail/tabw-tab.gown"), 6, "E105"),
        (
            include_str!("../../../tests/fail/tabw-writer.gown"),
            6,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
