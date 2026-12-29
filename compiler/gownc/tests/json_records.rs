use gownc::{check, emit_llvm};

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
