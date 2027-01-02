use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn default_v2_binding_and_explicit_aliases_stay_separate_from_legacy_json() {
    let src = include_str!("../../../tests/pass/go-json-v2.gown");
    let ir = emit_llvm(src).unwrap();
    for name in [
        "json.quote",
        "jsonv2.quote",
        "jsonv2.validate",
        "jsonv2.decodeBinary",
        "jsonv2.skipValue",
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
        .replace("\"encoding/json/v2\"", "v2 \"encoding/json/v2\"")
        .replace("json.", "v2.");
    assert_eq!(emit_llvm(&alias).unwrap(), ir);
    let collision = src.replace("legacy \"encoding/json\"", "\"encoding/json\"");
    assert_eq!(check(&collision).unwrap_err().code, "E101");
    let bad = "package main\nimport js \"encoding/json/v2\"\nfunc main(){ js.Marshal() }";
    let err = check(bad).unwrap_err();
    assert!(err.message.contains("js.Marshal"));
    assert!(!err.message.contains("jsonv2"));
}

#[test]
fn standalone_json_v2_generates_only_requested_adapters_in_alloc() {
    let src = r#"package main
import "encoding/json/v2"
type Entry struct { Name string; Count uint32; Data []byte }
func main() {
    var v Entry
    b, e := json.Marshal(v)
    json.Unmarshal(b, &mut v)
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.jsonv2.Marshal.record"));
    assert!(ir.contains("@gown.jsonv2.Unmarshal.record"));
    assert!(!ir.contains("@gown.jsonv2.MarshalWrite.record"));
    let e = check_with(
        src,
        Options {
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap_err();
    assert_eq!(e.code, "E302");
    assert!(!gownc::is_local_package_path("encoding/json/v2"));
}

#[test]
fn private_entry_points_unsupported_shapes_and_loan_conflicts_fail_before_ir() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jv2-alias.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-argument.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/jv2-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-badtype.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-bytes.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jv2-channel.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-fields.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jv2-helper.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jv2-indent.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jv2-lease.gown"),
            9,
            "E201",
        ),
        (include_str!("../../../tests/fail/jv2-move.gown"), 9, "E204"),
        (
            include_str!("../../../tests/fail/jv2-mutable.gown"),
            9,
            "E201",
        ),
        (include_str!("../../../tests/fail/jv2-old.gown"), 8, "E101"),
        (
            include_str!("../../../tests/fail/jv2-option.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-owner.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jv2-private.gown"),
            8,
            "E101",
        ),
        (include_str!("../../../tests/fail/jv2-read.gown"), 8, "E102"),
        (
            include_str!("../../../tests/fail/jv2-reader.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-readinput.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-shared.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jv2-storage.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-string.gown"),
            8,
            "E102",
        ),
        (include_str!("../../../tests/fail/jv2-tmp.gown"), 8, "E102"),
        (
            include_str!("../../../tests/fail/jv2-writeinput.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jv2-writer.gown"),
            8,
            "E102",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
