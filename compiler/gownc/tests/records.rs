use gownc::{check, emit_llvm};

fn reject(source: &str, code: &str) {
    let diag = check(source).expect_err(source);
    assert_eq!(diag.code, code, "{diag}");
    assert_eq!(emit_llvm(source).unwrap_err(), diag);
}

#[test]
fn ownership_applies_to_the_entire_record() {
    let source = include_str!("../../../tests/pass/owned-record.gown");
    check(source).unwrap();
    for (old, new, code) in [
        ("println(q.Last)", "s := q.Last", "E205"),
        ("println(q.Last)", "println(p.First)", "E204"),
        ("p.Last =", "p.First =", "E201"),
        ("p.Last =", "replace(&mut p); p.Last =", "E201"),
        ("dst &mut Pair", "dst &Pair", "E202"),
        ("ID int64", "ID int64 `json:\"last\"`", "E101"),
        ("json:\"last\"", "json:last", "E002"),
        ("parse: %w", "%w: %w", "E102"),
        ("parse: %w", "parse: %s", "E102"),
    ] {
        reject(&source.replace(old, new), code)
    }
}

#[test]
fn an_if_initializer_is_local_to_both_branches() {
    let source = r#"package main
func main() {
    if n := 42; n > 0 { println(n) } else { println(n) }
}"#;
    check(source).unwrap();
    reject(&source.replace("}\n}", "}\nprintln(n)\n}"), "E101");
}

#[test]
fn signed_integer_alias_covers_collections_and_generics() {
    check(
        r#"package main
func id[T any](x T) T { return x }
func main() {
    a := [1]int64{1}
    b := []int64{a[0]}
    var m map[string]int64
    m["x"] = id[int64](b[0])
}"#,
    )
    .unwrap();
}

#[test]
fn file_fields_move_with_the_record_and_cannot_escape_cleanup() {
    let app = |body: &str| {
        format!(
            r#"package main
import fs "os"
type Job struct {{ Stream fs.File; ID int }}
func inspect(f &fs.File) {{}}
func test(f fs.File) {{ {body} }}
func main() {{}}"#
        )
    };
    let ir = emit_llvm(&app(
        "var j Job; j.Stream = f; other := j; inspect(other.Stream)",
    ))
    .unwrap();
    assert!(ir.contains("call %error @gown.os.File.Close(ptr %file"));
    let zero =
        "package main\nimport \"os\"\ntype Job struct { File os.File }\nfunc main() { var j Job }";
    assert!(emit_llvm(zero)
        .unwrap()
        .contains("define internal %error @gown.os.File.Close("));
    for (body, code) in [
        ("j := Job{Stream: f}; inspect(f)", "E204"),
        ("j := Job{Stream: f}; k := j; inspect(j.Stream)", "E204"),
        ("j := Job{Stream: f}; file := j.Stream", "E205"),
        ("defer f.Close(); j := Job{Stream: f}", "E206"),
        (
            "var j Job; r := &j.Stream; j.Stream = f; inspect(r)",
            "E201",
        ),
        ("var j Job; r := &j.Stream; k := j; inspect(r)", "E201"),
        (
            "var j Job; r := &j.Stream; j = Job{Stream: f}; inspect(r)",
            "E201",
        ),
        ("var j Job; go inspect(j.Stream)", "E207"),
    ] {
        reject(&app(body), code);
    }
    check(&app(
        "var j Job; r := &j.Stream; j.ID = 7; inspect(r); j.Stream = f",
    ))
    .unwrap();
    check(include_str!("../../../tests/file-records.gown")).unwrap();
    reject(include_str!("../../../tests/fail/file-field.gown"), "E201");
}

#[test]
fn opaque_handles_are_excluded_from_json_and_abi_layouts() {
    let src = r#"package main
import ("os"; "encoding/json")
type Job struct { File os.File }
type Data struct { ID int }
func main() { var d Data; var buf []byte; json.Unmarshal(buf, &mut d) }"#;
    check(src).unwrap();
    reject(&src.replace("var d Data", "var d Job"), "E102");
    reject(&src.replace("type Job", "@repr(C) type Job"), "E301");
    reject(
        &src.replace("File os.File", "File os.File `json:\"file\"`"),
        "E102",
    );
    reject(&src.replace("File os.File", "File json.File"), "E101");
}
