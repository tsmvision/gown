use gownc::{check, emit_llvm};

#[test]
fn generate_only_requested_codecs_for_local_shapes() {
    let src = include_str!("../../../tests/data/json/shapes.gown");
    let ir = emit_llvm(src).unwrap();
    for symbol in [
        "json.Marshal.record1(",
        "json.UnmarshalRequired.record1(",
        "json.Marshal.map.record0(",
        "json.Unmarshal.ints3(",
        "errors.As(",
        "json.DecodeError.Path(",
    ] {
        assert!(ir.contains(symbol), "{symbol}");
    }
    assert!(!ir.contains("@gown.json.issue("));
    assert!(!ir.contains("@gown.json.Marshal.record0("));
}

#[test]
fn all_collection_adapters_validate_before_replacement() {
    for shape in [
        "int",
        "uint32",
        "string",
        "[]int",
        "[]byte",
        "[]string",
        "[3]int",
        "map[string]int",
        "map[string]string",
        "map[string]Meta",
        "[]Meta",
        "[][]byte",
        "map[string][]int",
    ] {
        let src=format!("package main\nimport \"encoding/json\"\ntype Meta struct{{Name string}}\nfunc main(){{var data []byte; var item {shape}; json.UnmarshalRequired(data,&mut item); json.Marshal(item)}}");
        emit_llvm(&src).unwrap_or_else(|e| panic!("{shape}: {e}"));
    }
}

#[test]
fn an_exclusive_slice_view_cannot_replace_the_owner() {
    let src = r#"package main
import "encoding/json"
func read(data &[]byte, view &mut []int) {
    json.Unmarshal(data, view)
}
func main() {}"#;
    let error = check(src).unwrap_err();
    assert_eq!(error.code, "E102");
    assert!(error.message.contains("whole owned destination"));
    assert_eq!(error, emit_llvm(src).unwrap_err());
}
