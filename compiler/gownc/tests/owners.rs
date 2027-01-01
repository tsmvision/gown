use gownc::{check, emit_llvm};

fn sample(body: &str) -> String {
    format!(
        "package main
import \"slices\"
type Row struct {{ Name string; Bytes []byte }}
func makeRow() Row {{ return Row{{Name: \"a\", Bytes: []byte{{42}}}} }}
func printRow(x &Row) {{ println(len(x.Bytes)) }}
func demo(n int) {{
{body}
}}
func main() {{ demo(1) }}"
    )
}

fn reject(body: &str, code: &str) {
    let src = sample(body);
    let d = check(&src).expect_err(body);
    assert_eq!(d.code, code, "{body}: {d}");
    assert!(d.span.line >= 7, "{d}");
    assert_eq!(emit_llvm(&src).unwrap_err(), d);
}

#[test]
fn initialized_prefix_and_independent_clones() {
    for src in [
        include_str!("../../../examples/owners.gown"),
        include_str!("../../../examples/nested.gown"),
        include_str!("../../../tests/pass/go-clone.gown"),
        include_str!("../../../tests/pass/owner-growth.gown"),
        include_str!("../../../tests/pass/owner-replace.gown"),
    ] {
        let ir = emit_llvm(src).unwrap();
        assert!(ir.contains("call void @owners.drop."));
    }
    let ir = emit_llvm(include_str!("../../../examples/owners.gown")).unwrap();
    for op in [
        "call %buf @owners.clone.",
        "call %buf @owners.extend(",
        "call void @owners.remove(",
        "call void @llvm.memmove.",
    ] {
        assert!(ir.contains(op), "{op}");
    }
    let nested = emit_llvm(include_str!("../../../examples/nested.gown")).unwrap();
    assert!(nested.contains("call void @nested.drop."));
}

#[test]
fn relocation_invalidates_views_and_consumption_marks_the_slot() {
    let accepted = include_str!("../../../tests/pass/owner-relocate.gown");
    check(accepted).unwrap();
    let ir = emit_llvm(accepted).unwrap();
    assert!(ir.contains("call %buf @owners.extend(") && ir.contains("call ptr @map.put("));
    for (source, code, line) in [
        (
            include_str!("../../../tests/fail/owner-loan.gown"),
            "E201",
            6,
        ),
        (
            include_str!("../../../tests/fail/owner-twice.gown"),
            "E209",
            8,
        ),
    ] {
        let issue = check(source).unwrap_err();
        assert_eq!((issue.code, issue.span.line), (code, line));
        assert_eq!(issue.related[0].0.line, if code == "E201" { 5 } else { 6 });
        assert_eq!(issue, emit_llvm(source).unwrap_err());
    }
}

#[test]
fn a_fixed_slot_must_be_ready_on_every_path() {
    for body in [
        "var rows [2]Row; rows[0] = makeRow(); printRow(rows[1])",
        "var rows [2]Row; if n > 1 { rows[0] = makeRow() }; printRow(rows[0])",
        "rows := [1]Row{makeRow()}; x := rows[0]; printRow(x); printRow(rows[0])",
        "var rows [2]Row; rows[1] = makeRow(); printRow(rows[n])",
        "var rows [2]Row; rows[1] = makeRow(); copy := slices.Clone(rows); printRow(copy[0])",
        "rows := [1]Row{makeRow()}; for n>0 { x:=rows[0]; printRow(x); n-- }",
        "rows := [2]Row{makeRow()}",
        "rows := make([]Row, 2)",
    ] {
        reject(body, "E209");
    }
    for body in [
        "var rows [2]Row; rows[0] = makeRow(); printRow(rows[0])",
        "var rows [1]Row; if n>1 { rows[0]=makeRow() } else { rows[0]=makeRow() }; printRow(rows[0])",
        "rows := [1]Row{makeRow()}; x := rows[0]; rows[0] = x; printRow(rows[0])",
        "var rows [65]Row; rows[64]=makeRow(); printRow(rows[64])",
        "rows := [1]Row{makeRow()}; for n>0 { x:=rows[0]; printRow(x); rows[0]=x; n-- }",
    ] { emit_llvm(&sample(body)).unwrap_or_else(|d| panic!("{body}: {d}")); }
}

#[test]
fn vacant_elements_report_only_a_move_that_reaches_the_read() {
    emit_llvm(include_str!("../../../tests/pass/owner-paths.gown")).unwrap();
    let source = include_str!("../../../tests/fail/owner-path.gown");
    let error = check(source).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E209", 12));
    assert_eq!(error.related[0].0.line, 9);
    assert!(error.related[0].1.contains("slots[0]"));
    assert_eq!(error.related[1].0.line, 6);
    assert_eq!(emit_llvm(source).unwrap_err(), error);

    let src =
        sample("rows := [1]Row{makeRow()}\nfor n > 0 {\n x := rows[0]\n printRow(x)\n n--\n}");
    let issue = check(&src).unwrap_err();
    assert_eq!((issue.code, issue.span.line), ("E209", 9));
    assert_eq!(issue.related[0].0.line, 9);
    assert!(issue.related[0].1.contains("previous loop iteration"));
    assert_eq!(emit_llvm(&src).unwrap_err(), issue);

    // The move cannot reach the failing read through a return or a refill.
    for end in ["return", "rows[0] = x"] {
        let src = sample(&format!(
            "var rows [1]Row\nif n > 0 {{ rows[0] = makeRow(); x := rows[0]; printRow(x); {end} }}\nprintRow(rows[0])"
        ));
        let issue = check(&src).unwrap_err();
        assert_eq!((issue.code, issue.span.line), ("E209", 9));
        assert_eq!(issue.related.len(), 1);
        assert_eq!(issue.related[0].0.line, 7);
        assert_eq!(emit_llvm(&src).unwrap_err(), issue);
    }
}

#[test]
fn initialization_and_moves_report_the_first_invalid_access() {
    for (body, code) in [
        ("printRow(rows[0])\nprintRow(x)", "E209"),
        ("printRow(x)\nprintRow(rows[0])", "E204"),
    ] {
        let src = sample(&format!(
            "var rows [1]Row\nx := makeRow()\ny := x\n{body}\nprintRow(y)"
        ));
        let issue = check(&src).unwrap_err();
        assert_eq!((issue.code, issue.span.line), (code, 10));
        assert_eq!(emit_llvm(&src).unwrap_err(), issue);
    }
}

#[test]
fn accesses_preserve_move_and_loan_boundaries() {
    for body in [
        "rows:=[]Row{makeRow()}; p:=&rows[0]; rows=append(rows,makeRow()); printRow(p)",
        "rows:=[]Row{makeRow()}; for _, x:=range rows { rows=append(rows,makeRow()); printRow(x) }",
        "rows:=[]Row{makeRow(),makeRow()}; p:=&rows[1]; x:=slices.Take(&mut rows,0); printRow(p)",
        "rows:=[]Row{makeRow()}; p:=&rows[0]; rows[0]=makeRow(); printRow(p)",
    ] {
        reject(body, "E201");
    }
    reject("x:=makeRow(); rows:=[]Row{x}; printRow(x)", "E204");
    reject("x:=makeRow(); y:=x.Bytes", "E205");
    reject("rows:=[]Row{makeRow()}; x:=rows[0]", "E205");
    reject(
        "rows:=[]Row{makeRow()}; for _,x:=range rows { x.Name=\"write\" }",
        "E202",
    );
    reject(
        "rows:=[]Row{makeRow()}; x:=slices.Take(&mut rows,0); printRow(rows[0])",
        "E104",
    );
    reject("rows:=make([]Row,0,4); x:=slices.Take(&mut rows,1)", "E104");
    reject("rows:=make([]Row,0,-1)", "E105");
    reject("rows:=make([]string,0,384307168202282326)", "E105");
    reject(
        "limit:=192153584101141163; rows:=make([]Row,0,limit)",
        "E105",
    );
    emit_llvm(&sample(
        "rows:=[]Row{makeRow()}; p:=&rows[0]; printRow(p); rows=append(rows,makeRow())",
    ))
    .unwrap();
}

#[test]
fn collection_boundaries_cannot_hide_external_resources() {
    let tagged = r#"package main
import "encoding/json"
type Data struct { Values []int `json:"data"` }
func main() {
    var dst Data
    encoded, err := json.Marshal(dst)
    if err == nil { json.Unmarshal(encoded, &mut dst) }
}"#;
    check(tagged).unwrap();
    emit_llvm(tagged).unwrap();
    for (decl, code) in [
        ("type Bad struct { Self Bad }", "E102"),
        ("@repr(C)\ntype Bad struct { Data []byte }", "E301"),
        (
            "type Bad struct { Data []int `json:\"data\"`; data int }",
            "E101",
        ),
        ("type Bad struct { Borrow &[]byte }", "E205"),
    ] {
        let source = format!("package main\n{decl}\nfunc main(){{}}");
        let d = check(&source).unwrap_err();
        assert_eq!(d.code, code, "{decl}: {d}");
        assert_eq!(d, emit_llvm(&source).unwrap_err());
    }
}

#[test]
fn length_and_capacity_take_a_shared_view_of_an_owner_slice_field() {
    let source = r#"package main
type Args struct { Names []string; Count int }
func sizes(a &Args) (int, int) { return len(a.Names), cap(a.Names) }
func main() {
    var a Args
    a.Names = []string{"a", "b"}
    n, c := sizes(a)
    if n != 2 || c < n { println("size") }
}"#;
    check(source).unwrap();
    emit_llvm(source).unwrap();
    for (bad, code) in [
        (source.replace("len(a.Names)", "len(a.Count)"), "E102"),
        (
            source.replace("n, c := sizes(a)", "moved := a; n, c := sizes(a)"),
            "E204",
        ),
    ] {
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, code, "{d}");
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}
