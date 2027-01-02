use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn csv_batch_access_uses_the_alias_and_the_writer_only_borrows() {
    let src = r#"package main
import ("bytes"; c "encoding/csv")
func main() {
    var input bytes.Buffer
    r := c.NewReader(&mut input)
    rows, e := r.ReadAll()
    if e != nil { return }
    var output bytes.Buffer
    w := c.NewWriter(&mut output)
    if w.WriteAll(rows) != nil { return }
    if len(rows) > 0 { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let e = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call { %buf, %error } @gown.csv.Reader.ReadAll("));
    assert!(ir.contains("call %error @gown.csv.Writer.WriteAll("));
    assert!(!ir.contains("call %buf @owners.clone.strings("));
}

#[test]
fn nested_string_storage_in_records_round_trips_through_json() {
    let src = r#"package main
import ("encoding/json"; "bytes"; "slices")
type Table struct { Name string; Rows [][]string }
func main() {
	data := [][]string{[]string{"text", "π"}, []string{"<", "t"}}
	t := Table{Name: "test", Rows: data}
	raw, err := json.Marshal(t)
	if err != nil { println("json") }
	var result Table
	if json.UnmarshalRequired(raw, &mut result) != nil { println("unmarshal") }
	again, status := json.Marshal(result)
	if status != nil || !bytes.Equal(again, raw) { println("lost") }
	first := slices.Take(&mut result.Rows, 0)
	println(len(first))
	println(len(result.Rows))
}
"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @owners.drop.strings("));
    assert!(ir.contains("call void @owners.drop.string("));
    let field = "package main\ntype Table struct { Rows [][]string }\nfunc main(){ var t Table; println(len(t.Rows)) }";
    let ir = emit_llvm(field).unwrap();
    for helper in ["strings", "string"] {
        assert!(ir.contains(&format!("define internal void @owners.drop.{helper}(")));
    }
}

#[test]
fn nested_rows_obey_move_and_borrow_checks_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/csvb-arity.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvb-assignment.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvb-batch.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-borrow.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-clone.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-deeper.gown"),
            8,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/csvb-err.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvb-field.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/csvb-hole.gown"),
            10,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvb-mode.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvb-move.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/csvb-owned.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvb-private.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/csvb-reader.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvb-readonly.gown"),
            11,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvb-reuse.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-sink.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-type.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvb-write-loan.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvb-write.gown"),
            12,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
