use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn canonical_json_checks_dynamic_width_and_uses_ordered_member_indices() {
    let src = include_str!("../../../tests/pass/go-jsontext-canonical.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.jsontext.reorder("));
    assert!(ir.contains("@gown.jsontext.AppendFloat("));
    assert!(ir.contains("call void @gown.internal.checkSlice("));
    assert!(ir.contains("@gown.sort.Sort("));
}

#[test]
fn allocation_only_json_keeps_raw_formatting_without_native_float_calls() {
    let src = r#"package main
import js "encoding/json/jsontext"
func main() {
    var value js.Value
    value.Format()
}"#;
    let options = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(src, options).unwrap();
    for unsupported in [
        "value.Canonicalize()",
        "out := js.AppendFloat([]byte{}, 1.0, 64)",
    ] {
        let bad = src.replace("value.Format()", unsupported);
        check(&bad).unwrap();
        assert!(check_with(&bad, options).is_err());
    }
}

#[test]
fn aliases_moves_wrong_arity_and_private_helpers_fail_before_lowering() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jcanon-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jcanon-bits.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/jcanon-borrow.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jcanon-canon.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jcanon-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jcanon-negative.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/jcanon-order.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jcanon-owned.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jcanon-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jcanon-read.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jcanon-sum.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/jcanon-type.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jcanon-zero.gown"),
            6,
            "E105",
        ),
    ] {
        let e = check(src).unwrap_err();
        assert_eq!((e.code, e.span.line), (code, line), "{src}");
        assert_eq!(e, emit_llvm(src).unwrap_err());
    }
}
