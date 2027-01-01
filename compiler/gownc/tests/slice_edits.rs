use gownc::{check, emit_llvm, format_files};

#[test]
fn invalid_edits_and_moved_owners_stop_before_llvm() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/slice-edit-index.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-range.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-delete.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-result.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-negative.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-overflow.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-growth.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-moved.gown"),
            6,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-spread.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/slice-edit-loan.gown"),
            7,
            "E201",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn preserve_known_lengths_but_do_not_guess_predicate_results() {
    for (body, code) in [
        (
            "xs := slices.Insert([]int{0}, 0, 2, 4); println(xs[3])",
            "E104",
        ),
        (
            "xs := slices.Replace([]int{1,2}, 0, 2, 4); println(xs[1])",
            "E104",
        ),
        ("xs := slices.Grow([]int{1}, 8); println(xs[1])", "E104"),
        ("xs := slices.Clip([]int{1}); println(xs[1])", "E104"),
        ("slices.Grow([]int{}, -1)", "E105"),
        (
            "xs := []int{3,4}; ys := slices.Repeat(xs, 2); println(ys[4])",
            "E104",
        ),
        ("xs := slices.Concat(); println(xs[0])", "E104"),
        ("xs := []int{1}; slices.Insert(xs, 0, xs...)", "E204"),
        ("xs := []int{1}; slices.Concat(xs[:])", "E205"),
        ("slices.Concat([]byte{1})", "E102"),
        ("slices.finishInts([]int{1}, 2, true)", "E101"),
    ] {
        let src = format!("package main\nimport \"slices\"\nfunc main() {{ {body} }}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
    let src = include_str!("../../../tests/pass/go-slice-edits.gown");
    emit_llvm(src).unwrap();
    let dynamic = "package main\nimport \"slices\"\nfunc drop(x int) bool { return x < 0 }\nfunc main() { s := slices.DeleteFunc([]int{1,2}, drop); println(s[1]) }";
    emit_llvm(dynamic).unwrap();
}

#[test]
fn variadic_numeric_slices_transfer_each_owner_once() {
    for element in ["int", "int64", "byte", "uint8"] {
        let src = format!("package main\nfunc n(rows ...[]{element}) int {{ return len(rows) }}\nfunc main() {{ s := []{element}{{1}}; n(s); n(); n([][]{element}{{}}...) }}\n");
        emit_llvm(&src).unwrap();
        let formatted = format_files(&[&src]).unwrap();
        emit_llvm(&formatted[0]).unwrap();
        let bad = src.replace("n(s)", "n(s,s)");
        assert_eq!(check(&bad).unwrap_err().code, "E204");
    }
}
