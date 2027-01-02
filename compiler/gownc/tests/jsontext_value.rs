use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn values_share_their_formatting_implementation_across_aliases() {
    let src = include_str!("../../../tests/pass/go-jsontext-value.gown");
    let ir = emit_llvm(src).unwrap();
    for function in [
        "AppendFormat",
        "AppendFormatString",
        "AppendUnquote",
        "AppendQuote",
        "normalize",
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
fn raw_json_values_outlive_their_input_and_copy_on_export() {
    let src = r#"package main
import "encoding/json/jsontext"
func owned() jsontext.Value {
    var value jsontext.Value
    src := []byte{49}
    value.UnmarshalJSON(src)
    src[0] = 48
    return value
}
func main() {
    raw := owned()
    clone := raw.Clone()
    b, err := raw.MarshalJSON()
    raw.Format()
    clone.Indent()
    if err == nil && clone.IsValid() && raw.Kind() == jsontext.KindNumber { b[0] = 48 }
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
}

#[test]
fn aliases_moves_wrong_arity_and_private_helpers_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jvalue-alias.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jvalue-assign.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-clone.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jvalue-compact.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalue-dst.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jvalue-format.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-held.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalue-helper.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jvalue-indent.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-key.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-mut.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalue-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jvalue-read.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalue-return.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jvalue-source.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jvalue-text.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-type.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jvalue-uses.gown"),
            6,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
