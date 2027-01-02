use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn checked_byte_and_string_inputs_share_the_same_quoted_representation() {
    let src = include_str!("../../../tests/pass/go-jsontext-quote.gown");
    let ir = emit_llvm(src).unwrap();
    for function in [
        "AppendQuote",
        "AppendQuoteString",
        "AppendUnquote",
        "AppendUnquoteString",
    ] {
        assert!(ir.contains(&format!("@gown.jsontext.{function}(")));
    }
    let named = src
        .replace(
            "\"encoding/json/jsontext\"",
            "wire \"encoding/json/jsontext\"",
        )
        .replace("jsontext.", "wire.");
    check(&named).unwrap();
}

#[test]
fn encoding_json_and_jsontext_have_distinct_names_and_require_allocation() {
    let src = r#"package main
import ("encoding/json"; "encoding/json/jsontext")
func main() {
    b := []byte{97}
    result, err := jsontext.AppendQuote([]byte{}, b)
    b[0] = 98
    if err == nil && json.Valid(result) {
        out, failure := jsontext.AppendUnquote([]byte{}, result)
        if failure != nil { return }
        result[1] = 99
    }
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
    assert_eq!((e.code, e.span.line), ("E302", 2));
    assert!(!gownc::is_local_package_path("encoding/json/jsontext"));
}

#[test]
fn aliases_moves_wrong_arity_and_private_helpers_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jtext-alias.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jtext-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-bytes.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-dst.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jtext-escape.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jtext-extra.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-input.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jtext-int.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jtext-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jtext-results.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-retained.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jtext-reverse.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jtext-share.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/jtext-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jtext-text.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jtext-unit.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jtext-view.gown"),
            6,
            "E204",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
