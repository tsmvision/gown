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
