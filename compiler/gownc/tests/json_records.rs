use gownc::{check, emit_llvm};

#[test]
fn field_tags_use_the_pinned_letter_digit_and_punctuation_sets() {
    let source = |key: &str| {
        format!("package main\ntype T struct {{ F int `json:\"{key}\"` }}\nfunc main() {{}}")
    };
    for key in [
        "$%-/",
        "text/html%",
        "a|b||",
        "色は匂へど",
        "𐐀٠𝟎",
        "ªµ",
        "Ა",
        "𞤀",
    ] {
        check(&source(key)).unwrap();
    }
    for key in [
        "", "a b", "a,b", "a'b", "a\"b", "a\\b", "©", "«", "²", "Ⅲ", "e\u{301}", "🦀",
    ] {
        let src = source(key);
        let d = check(&src).expect_err(key);
        assert_eq!((d.code, d.span.line, d.span.column), ("E002", 2, 23), "{d}");
        assert_eq!(d, emit_llvm(&src).unwrap_err());
    }
    let duplicate = source("a|b").replace("F int", "A int `json:\"a|b\"`; F int");
    let d = check(&duplicate).unwrap_err();
    assert_eq!(d.code, "E101");
    assert_eq!(d, emit_llvm(&duplicate).unwrap_err());
}

#[test]
fn decoders_use_nominal_types_and_an_isolated_scope() {
    let source = r#"package main
import "encoding/json"
type Target struct { key int }
type Label struct { Text string `json:"label"` }
type Other struct { Name string }
func parsed() {}
func decode(data &[]byte, dst &mut Label) error {
    return json.Unmarshal(data, dst)
}
func main() {
    var t Target
    var l Label
    var data []byte
    json.Unmarshal(data, &mut t)
    decode(data, &mut l)
    json.Unmarshal(data, &mut l)
}"#;
    let ir = emit_llvm(source).unwrap();
    for id in [0, 1] {
        let symbol = format!("define internal %error @gown.json.Unmarshal.record{id}(");
        assert_eq!(ir.matches(&symbol).count(), 1);
    }
    assert!(!ir.contains("json.Unmarshal.record2"));
}

#[test]
fn ordinary_argument_and_lifetime_checks_apply_to_record_outputs() {
    let source = include_str!("../../../examples/load-user.gown");
    for (old, new, code) in [
        ("&mut u", "&u", "E102"),
        ("&mut u", "u", "E203"),
        ("return u, nil", "copy := u; return u, nil", "E204"),
        (
            "json.Unmarshal(data, &mut u)",
            "json.decodedText(data)",
            "E101",
        ),
        ("json.Unmarshal(data, &mut u)", "json.text(data, 0)", "E101"),
        ("json.Unmarshal(data, &mut u)", "decodedText(data)", "E101"),
    ] {
        let changed = source.replace(old, new);
        let diagnostic = check(&changed).expect_err(&changed);
        assert_eq!(diagnostic.code, code, "{diagnostic}");
        assert_eq!(emit_llvm(&changed).unwrap_err(), diagnostic);
    }
    let conflict = include_str!("../../../tests/fail/json-record.gown");
    let diagnostic = check(conflict).unwrap_err();
    assert_eq!(diagnostic.code, "E201");
    assert_eq!(emit_llvm(conflict).unwrap_err(), diagnostic);
}

#[test]
fn unsigned_decoding_uses_the_destination_without_repeating_indices() {
    let program = r#"package main
import wire "encoding/json"
type Frame struct { label string; seq uint32 }
func index(count &mut int) int { *count++; return 0 }
func fill(data &[]byte, out &mut uint32) error {
    return wire.Unmarshal(data, out)
}
func main() {
    data := []byte{52, 50}
    var count int
    var values [2]uint32
    wire.Unmarshal(data, &mut values[index(&mut count)])
    var frame Frame
    wire.Unmarshal(data, &mut frame.seq)
    fill(data, &mut frame.seq)
}"#;
    let ir = emit_llvm(program).unwrap();
    assert_eq!(ir.matches("call i64 @gown.index(").count(), 1);
    assert_eq!(
        ir.matches("call %error @gown.json.Unmarshal.word(").count(),
        3
    );
    for (from, to, expected) in [
        ("&mut values[index(&mut count)]", "&mut values[2]", "E104"),
        (
            "wire.Unmarshal(data, &mut frame.seq)",
            "wire.Unmarshal(data, &frame.seq)",
            "E102",
        ),
        ("out &mut uint32", "out &uint32", "E203"),
        (
            "wire.Unmarshal(data, out)",
            "wire.unmarshalWord(data, out)",
            "E101",
        ),
        (
            "wire.Unmarshal(data, out)",
            "wire.Unmarshal[uint32](data, out)",
            "E101",
        ),
        ("wire.Unmarshal(data, out)", "wire.word(data, 0)", "E101"),
    ] {
        let src = program.replace(from, to);
        let d = check(&src).expect_err(to);
        assert_eq!(d.code, expected, "{d}: {to}");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
    let conflict = include_str!("../../../tests/fail/json-word-loan.gown");
    let d = check(conflict).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E201", 9));
    assert_eq!(emit_llvm(conflict).unwrap_err(), d);
}
