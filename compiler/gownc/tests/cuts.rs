use gownc::{check, emit_llvm};

#[test]
fn cuts_reject_bad_lengths_callbacks_and_borrows_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/cut-bound.gown"),
            6,
            "E104",
        ),
        (include_str!("../../../tests/fail/cut-last.gown"), 8, "E104"),
        (include_str!("../../../tests/fail/cut-loan.gown"), 7, "E201"),
        (
            include_str!("../../../tests/fail/cut-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/cut-overflow.gown"),
            8,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/cut-prefix.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/cut-replace.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/cut-suffix.gown"),
            8,
            "E104",
        ),
        (include_str!("../../../tests/fail/cut-test.gown"), 5, "E102"),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn cut_results_outlive_borrowed_inputs_and_unknown_lengths_keep_runtime_checks() {
    emit_llvm(include_str!("../../../tests/pass/go-cuts.gown")).unwrap();
    let src = r#"package main
import ("strings"; "bytes")
func split(data &[]byte, key &[]byte) ([]byte, []byte) {
    left, right, _ := bytes.Cut(data, key)
    return left, right
}
func last(input &string, key &string) int {
    a, _, _ := strings.CutLast(input, key)
    return a[0]
}
func main() {
    x := []byte{1,2,3}
    key := []byte{2}
    a, b := split(x, key)
    x[0] = 7
    b[0] = a[0]
    println(last("ax", "x"))
}"#;
    let ir = emit_llvm(src).unwrap();
    let last = ir
        .split("define internal i64 @gown.last(")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert!(last.contains("@gown.strings.CutLast("));
    assert!(last.contains("call ptr @buf.at("), "{last}");
}

#[test]
fn empty_separators_and_misses_use_the_correct_side() {
    let pre = "package main\nimport \"strings\"\nfunc main() {\n";
    for (expr, use_it) in [
        ("a, _, _ := strings.Cut(\"α\", \"\")", "a[0]"),
        ("_, b, _ := strings.CutLast(\"α\", \"\")", "b[0]"),
        ("_, b, _ := strings.Cut(\"a\", \"ab\")", "b[0]"),
        ("b := strings.ToValidUTF8(\"α\", \"\")", "b[2]"),
    ] {
        let src = format!("{pre}{expr}\nprintln({use_it})\n}}");
        let err = check(&src).expect_err(&src);
        assert_eq!(err.code, "E104", "{src} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
