use gownc::{check, emit_llvm};

#[test]
fn submatches_outlive_aliased_pattern_and_input() {
    let src = r#"package main
import rx "regexp"
func find() [][][]byte {
    r, e := rx.Compile("(a)(b)?")
    input := []byte{97,98,97}
    return r.FindAllSubmatch(input, -1)
}
func main() {
    result := find()
    for _, row := range result {
        for _, part := range row { println(len(part)) }
    }
}"#;
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains(".FindAllSubmatch("));
    assert!(ir.contains("call %buf @gown.regexp.offsets("));
}

#[test]
fn nested_record_fields_keep_their_cleanup_and_json_adapters() {
    let src = r#"package main
import ("encoding/json"; "bytes"; "slices")
type Groups struct { Data [][][]uint8; Label string }
func main() {
	row := [][]byte{[]byte{0, 128, 255}, []byte{1, 2}}
	data := [][][]byte{row}
	t := Groups{Data: data, Label: "test"}
	raw, err := json.Marshal(t)
	if err != nil { println("marshal"); return }
	var result Groups
	if json.UnmarshalRequired(raw, &mut result) != nil { println("unmarshal"); return }
	again, status := json.Marshal(result)
	if status != nil || !bytes.Equal(again, raw) { println("lost"); return }
	first := slices.Take(&mut result.Data, 0)
	val := slices.Take(&mut first, 0)
	if val[2] == 255 && len(first) == 1 && len(result.Data) == 0 { println("ok") }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @owners.drop.byte.slices("));
    assert!(ir.contains("call void @owners.drop.bytes("));
    let field = "package main\ntype Table struct { Rows [][][]byte }\nfunc main(){ var t Table; println(len(t.Rows)) }";
    let ir = emit_llvm(field).unwrap();
    for helper in ["byte.slices", "bytes"] {
        assert!(ir.contains(&format!("define internal void @owners.drop.{helper}(")));
    }
}

#[test]
fn capture_arguments_rows_and_results_obey_the_ordinary_owner_rules() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/recap-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-assign.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-borrow.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/recap-clone.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/recap-count.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-deeper.gown"),
            6,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/recap-duplicate.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/recap-exclusive.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-hole.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/recap-input.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-int.gown"),
            6,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/recap-method.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/recap-owner.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/recap-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/recap-readonly.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/recap-row.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/recap-take.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/recap-type.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/recap-wrong.gown"),
            7,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
