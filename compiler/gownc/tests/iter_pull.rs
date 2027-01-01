use gownc::{check, emit_llvm};

#[test]
fn pull_rejects_eager_mutation_moves_and_escaping_callables() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/pull-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pull-callback.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pull-conflict.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pull-count.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pull-escape.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/pull-move.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pull-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/pull-overlap.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pull-result.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/pull-source.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pull-stop.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pull-task.gown"),
            7,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn pull_captures_the_source_once_and_uses_a_local_cursor() {
    let src = include_str!("../../../tests/pass/go-iter-pull.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.offset(").count(), 1);
    let body = ir
        .split("define internal void @gown.integers(")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert!(body.contains("call { i64, i64 } @gown.iter.nextInt("));
    assert!(body.contains("call { i64, i64, i64 } @gown.iter.pairInt("));
    assert!(!body.contains("@gown.slices.Clone"));
    assert!(!body.contains("coro"));
    assert!(!body.contains("@defer."));
    assert!(gownc::standard_packages().any(|name| name == "iter"));
    assert!(!gownc::is_local_package_path("iter"));
}

#[test]
fn cannot_forge_or_retain_cursor_functions() {
    let pre = "package main\nimport (\"iter\"; \"slices\")\nfunc main() {\nx := []int{1, 2}\n";
    for (body, code) in [
        (
            "next, stop := iter.Pull(slices.Values(x)); next, done := iter.Pull(slices.Values(x))",
            "E101",
        ),
        (
            "next, stop := iter.Pull(slices.Values(x)); defer next()",
            "E205",
        ),
        (
            "next, stop := iter.Pull(slices.Values(x)); go stop()",
            "E205",
        ),
        (
            "next, stop := iter.Pull(slices.Values(x)); x[0] = 0; next()",
            "E201",
        ),
        (
            "next, stop := iter.Pull2(slices.All(x)); stop(); stop(1)",
            "E102",
        ),
        ("next, stop := iter.Pull2(slices.Values(x))", "E102"),
        ("next, stop := iter.Pull(slices.All(x))", "E102"),
        (
            "next, stop := iter.Pull(slices.Values(x), slices.Values(x))",
            "E102",
        ),
        ("i := 0; iter.stop(&mut i)", "E101"),
        (
            "if true { next, stop := iter.Pull(slices.Values(x)); stop() }; next()",
            "E101",
        ),
    ] {
        let src = format!("{pre}{body}\n}}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body} {err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
