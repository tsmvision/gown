use gownc::{
    check, check_with, doc_files, emit_llvm, emit_llvm_with_packages, format_files, Options,
    Package, Profile,
};

fn rejected(source: &str, code: &str) {
    let error = check(source).expect_err(source);
    assert_eq!(error.code, code, "{error:?}");
    assert_eq!(emit_llvm(source).unwrap_err(), error);
}

#[test]
fn variadic_owners_evaluate_once_and_move_on_expansion() {
    let app = include_str!("../../../examples/variadic.gown");
    let ir = emit_llvm(app).unwrap();
    assert_eq!(ir.matches("call i64 @gown.next(").count(), 3);
    assert!(ir.contains("call i64 @gown.sum("));
    let bad = include_str!("../../../tests/fail/variadic-moved.gown");
    rejected(bad, "E204");
    assert_eq!(check(bad).unwrap_err().span.line, 8);
    let core = Options {
        profile: Profile::Core,
        ..Default::default()
    };
    assert_eq!(
        check_with(
            "package main\nfunc count(xs ...int) int { return len(xs) }\nfunc main() { count() }",
            core
        )
        .unwrap_err()
        .code,
        "E302"
    );
}

#[test]
fn spread_captures_the_owner_when_a_worker_launches() {
    let app="package main\nfunc total(xs ...int) int { return len(xs) }\nfunc main() { values := []int{4, 2}; out := make(chan int); go func() { out <- total(values...) }(); println(<-out) }";
    emit_llvm(app).unwrap();
    rejected(
        &app.replace("println(<-out)", "println(len(values))"),
        "E204",
    );
}

#[test]
fn only_the_last_parameter_and_its_entire_tail_may_use_ellipsis() {
    for params in ["xs ...int, y int", "xs, ys ...int", "xs ...bool", "xs ..."] {
        rejected(
            &format!("package main\nfunc f({params}) {{}}\nfunc main() {{}}"),
            "E102",
        );
    }
    for call in [
        "f()",
        "f(1, true)",
        "f(1, xs)",
        "f(1, xs..., 1)",
        "f(1, 2, xs...)",
        "f(xs...)",
        "fixed(xs...)",
        "f(1, 3...)",
        "f(1, []byte{2}...)",
    ] {
        let src = format!("package main\nfunc f(k int, rest ...int) {{}}\nfunc fixed(v []int) {{}}\nfunc main() {{ xs := []int{{2}}; {call} }}");
        rejected(&src, "E102");
    }
    let bad = "package main\nfunc f(v ...int) {}\nfunc main() { f(1, true) }";
    let at = check(bad).unwrap_err().span;
    assert_eq!((at.line, at.column), (3, 20));
}

#[test]
fn exported_variadic_signatures_survive_aliasing_and_formatting() {
    let src = "package math\nfunc Sum(xs... int) int {return len(xs)}\nfunc Test(xs []int) int {return Sum(xs ...)}\n";
    let formatted = format_files(&[src]).unwrap();
    let text = formatted[0].as_str();
    assert!(text.contains("Sum(xs ...int)"));
    assert!(text.contains("Sum(xs...)"));
    assert_eq!(format_files(&[text]).unwrap(), formatted);
    let api = doc_files(&[text], Options::default(), &[], None).unwrap();
    assert!(api.contains("xs: variadic, owns the argument slice"));
    let files = [Package {
        path: "demo/math",
        source: text,
    }];
    let main = "package main\nimport m \"demo/math\"\nfunc Sum(xs []int) int { return len(xs) }\nfunc main() { println(m.Sum(2, 3)); println(m.Sum()); println(Sum([]int{1})) }";
    let ir = emit_llvm_with_packages(main, Options::default(), &files).unwrap();
    assert!(ir.contains("@gown.local.0.Sum("));
    let shadow = main.replace("Sum([]int{1})", "Sum(1, 2)");
    let err = emit_llvm_with_packages(&shadow, Options::default(), &files).unwrap_err();
    assert_eq!(err.diagnostic.code, "E102");
}
