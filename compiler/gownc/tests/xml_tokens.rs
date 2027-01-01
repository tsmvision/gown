use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn attribute_copies_and_qualified_slice_fields_preserve_nominal_types() {
    let src = r#"package main
import (
    x "encoding/xml"
    "slices"
)
type Node struct { Children []x.StartElement }
func main() {
    var n Node
    var e x.StartElement
    end := e.End()
    entries := &n.Children
    copy := slices.Clone(entries)
    n.Children = copy
}"#;
    let opts = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, opts(Profile::Alloc)).unwrap();
    let error = check_with(src, opts(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 3));
    assert!(emit_llvm(src)
        .unwrap()
        .contains("call %buf @owners.clone.record."));
}

#[test]
fn a_slice_field_alone_keeps_its_nested_element_helpers() {
    let src = r#"package main
type Key struct { Text string }
type Item struct { Key Key }
type Root struct { Items []Item }
func main() { var root Root }"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal void @owners.drop.record.1("));
    assert!(ir.contains("define internal void @nested.drop.1("));
    assert!(ir.contains("%nested.1 = type"));
}

#[test]
fn repeated_slice_paths_are_bounded_before_expanding_json() {
    let mut src =
        "package main\nimport \"encoding/json\"\ntype R0 struct { S string }\n".to_owned();
    for n in 1..=14 {
        src.push_str(&format!(
            "type R{n} struct {{ A []R{0}; B []R{0} }}\n",
            n - 1
        ));
    }
    let ok = format!("{src}func main() {{ var data R14 }}");
    check(&ok).unwrap();
    let bad = format!("{src}func main() {{ var data R14; json.Marshal(data) }}");
    let d = check(&bad).unwrap_err();
    assert_eq!(d.code, "E102");
    assert!(d.message.contains("expanded JSON record"));
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);

    let mut deep = "package main\ntype V0 struct { S string }\n".to_owned();
    for n in 1..=32 {
        deep.push_str(&format!("type V{n} struct {{ Entries []V{} }}\n", n - 1));
    }
    check(&format!("{deep}func main() {{ var tree V32 }}")).unwrap();
    let d = check(&format!(
        "{deep}type V33 struct {{ Entries []V32 }}\nfunc main() {{}}"
    ))
    .unwrap_err();
    assert!(d.message.contains("32 levels"));
}

#[test]
fn reject_escaping_or_unrepresentable_element_data() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/xtok-alias.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xtok-copy.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/xtok-field.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/xtok-move.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/xtok-parent.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xtok-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/xtok-target.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/xtok-type.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rslice-cleanup.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rslice-dangling.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rslice-decl.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rslice-file.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rslice-layout.gown"),
            8,
            "E301",
        ),
        (
            include_str!("../../../tests/fail/rslice-scalar.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rslice-self.gown"),
            6,
            "E101",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
