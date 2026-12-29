use gownc::{check, emit_llvm};

#[test]
fn results_keep_their_types_and_order() {
    let src = r#"package main
import "errors"
func read(n int) (int, uint32, bool, error) {
    if n < 0 { return n, 0, false, errors.New("invalid") }
    return n, 4294967295, true, nil
}
func main() {
    n, width, ok, err := read(1)
    if ok { println(n) }
    if err == nil { println(width) }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal { i64, i32, i64, %error } @gown.read"));
    assert!(ir.contains("extractvalue { i64, i32, i64, %error }"));
    assert!(ir.contains("icmp eq ptr"));
    for (old, new, code) in [
        ("return n, 0, false,", "return n, 0,", "E103"),
        ("return n, 0, false,", "return n, false, 0,", "E103"),
        ("n, width, ok, err :=", "n, width, ok :=", "E102"),
        ("n, width, ok, err :=", "n :=", "E102"),
        ("n, width, ok, err :=", "n, n, ok, err :=", "E101"),
        ("err == nil", "err == 0", "E102"),
        ("err == nil", "err > nil", "E102"),
        ("true, nil", "true, n", "E103"),
        (
            "int, uint32, bool, error",
            "int, []byte, bool, error",
            "E103",
        ),
    ] {
        let case = src.replace(old, new);
        let error = check(&case).expect_err(&case);
        assert_eq!(code, error.code, "{case}: {error}");
        assert_eq!(emit_llvm(&case).unwrap_err(), error);
    }
}

#[test]
fn returned_owners_move_once_and_discarded_results_are_freed() {
    let src = include_str!("../../../tests/pass/results.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("define internal { %buf, %buf, %error } @gown.pair"));
    let bad = src
        .replace("[]int", "[]byte")
        .replace("return a, b, nil", "return a, a, nil");
    let err = check(&bad).unwrap_err();
    assert_eq!(err.code, "E204");
    assert_eq!(emit_llvm(&bad).unwrap_err(), err);
    let moved = src.replace("return a, b, nil", "left := a; return a, b, nil");
    assert_eq!(check(&moved).unwrap_err().code, "E204");
}

#[test]
fn json_uses_the_normal_borrow_checker() {
    let src = include_str!("../../../tests/fail/json-output.gown");
    let err = check(src).unwrap_err();
    assert_eq!((err.code, err.span.line, err.span.column), ("E102", 8, 23));
    assert!(err.message.contains("&mut n"));
    check(&src.replace("&n", "&mut n")).unwrap();
    let err = check(&src.replace(
        "json.Unmarshal(data, &n)",
        "r := &n; json.Unmarshal(data, &mut n); println(*r)",
    ))
    .unwrap_err();
    assert_eq!(err.code, "E201");
    let ir = emit_llvm(include_str!("../../../examples/json.gown")).unwrap();
    assert!(ir.contains("call %error @gown.json.Unmarshal("));
    assert!(!ir.contains("json.errors.New"));
}
