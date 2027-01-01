use gownc::{check, check_with, doc_files, emit_llvm, format_files, Options, Profile};

#[test]
fn local_mappers_only_need_allocation_and_release_the_argument_borrow() {
    let src = r#"package main
func Apply(fn func(&string) string, s &string) string { return fn(s) }
func main() {
    key := "value"
    name := Apply(func(s &string) string { return s + "!" }, key)
    key = "updated"
    next := name
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 2));
    let api = doc_files(&[src], options(Profile::Alloc), &[], None).unwrap();
    assert!(api.contains("fn: synchronous callback"));
    let formatted = format_files(&[src]).unwrap();
    check(&formatted[0]).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %buf %a0(ptr "));
    for spelling in [
        "func(&mut string) string",
        "func(&string) int",
        "func(&string)",
        "func(&string, &string) string",
    ] {
        let bad = src.replace("func(&string) string", spelling);
        let diagnostic = check(&bad).unwrap_err();
        assert_eq!(diagnostic.code, "E002", "{bad}");
        assert_eq!(emit_llvm(&bad).unwrap_err(), diagnostic);
    }
}

#[test]
fn bundled_expansion_uses_the_callers_record_layout_for_bound_methods() {
    let src = include_str!("../../../tests/pass/go-expand.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("ptr @gown.os.Getenv"));
    assert!(ir.contains("call %buf @gown.bound."));
    assert!(ir.contains("call %buf %a1(ptr "));
    let alias = src.replace("\"os\"", "host \"os\"").replace("os.", "host.");
    check(&alias).unwrap();
    let error = check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap_err();
    assert_eq!(error.code, "E302");
}

#[test]
fn reject_escaping_and_incompatible_text_mappers() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/expand-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/expand-borrow.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/expand-escape.gown"),
            4,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/expand-foreign.gown"),
            4,
            "E301",
        ),
        (
            include_str!("../../../tests/fail/expand-input.gown"),
            3,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/expand-mode.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/expand-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/expand-mut.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/expand-receiver.gown"),
            8,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/expand-result-move.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/expand-result.gown"),
            4,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/expand-task.gown"),
            5,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/expand-view.gown"),
            4,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
