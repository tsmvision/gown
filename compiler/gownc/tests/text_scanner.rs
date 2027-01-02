use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn scanner_uses_checked_source_and_allows_custom_predicates() {
    let src = include_str!("../../../tests/pass/go-text-scanner.gown");
    let ir = emit_llvm(src).unwrap();
    for function in ["TokenString", "badSeparator", "decode"] {
        assert!(ir.contains(&format!("@gown.scanner.{function}(")));
    }
    let aliased = src
        .replace("\"text/scanner\"", "scan \"text/scanner\"")
        .replace("scanner.", "scan.");
    check(&aliased).unwrap();
}

#[test]
fn scanner_init_ends_the_reader_loan_and_tokens_survive_a_reset() {
    let src = r#"package main
import ("bytes"; sc "text/scanner")
func main() {
    var s sc.Scanner
    b := bytes.NewBufferString("abc")
    s.Init(&mut b)
    b.Reset()
    s.Scan()
    text := s.TokenText()
    s.Init(&mut b)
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
    assert!(!gownc::is_local_package_path("text/scanner"));
}

#[test]
fn scanner_rejects_private_fields_bad_calls_and_invalid_loans() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/tscan-alias.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tscan-argument.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-arity.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-borrow.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tscan-bytes.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tscan-callback.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-field.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tscan-helper.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tscan-loan.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/tscan-mode.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-move.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/tscan-mutate.gown"),
            8,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/tscan-nonreader.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-overwrite.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tscan-pos.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/tscan-private.gown"),
            7,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/tscan-ptr.gown"),
            7,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tscan-reader.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/tscan-receiver.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/tscan-text.gown"),
            9,
            "E204",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
