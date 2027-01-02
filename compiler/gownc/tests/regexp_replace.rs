use gownc::{check, check_with, doc_files, emit_llvm, format_files, Options, Profile};

#[test]
fn synchronous_byte_mappers_borrow_the_input_and_transfer_the_result() {
    let src = r#"package main
func Apply(fn func(&[]byte) []uint8, b &[]byte) []byte { return fn(b[1:]) }
func main() {
    b := []byte{0, 97}
    out := Apply(func(data &[]byte) []byte {
        buf := make([]byte, len(data))
        copy(&mut buf, data)
        return buf
    }, b)
    b[0] = 1
    if out[0] != 97 { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let e = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let api = doc_files(&[src], options(Profile::Alloc), &[], None).unwrap();
    assert!(api.contains("fn: synchronous callback"));
    check(&format_files(&[src]).unwrap()[0]).unwrap();
    assert!(emit_llvm(src).unwrap().contains("call %buf %a0(ptr %view"));
}

#[test]
fn regexp_bound_mappers_use_their_caller_layout_and_text_serialization_is_exclusive() {
    let src = include_str!("../../../tests/pass/go-regexp-replace.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %buf @gown.bound."));
    assert!(ir.contains(".UnmarshalText("));
    assert!(ir.contains(".ReplaceAllFunc("));
    let aliased = src
        .replace("\"regexp\"", "rx \"regexp\"")
        .replace("regexp.", "rx.");
    check_with(
        &aliased,
        Options {
            profile: Profile::Std,
            ..Options::default()
        },
    )
    .unwrap();
}

#[test]
fn reject_invalid_replacements_unsafe_callbacks_and_live_source_aliases() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/rerep-arity.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-borrow.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rerep-call.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-dst.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rerep-escape.gown"),
            5,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/rerep-exclusive.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-expand.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rerep-foreign.gown"),
            4,
            "E301",
        ),
        (
            include_str!("../../../tests/fail/rerep-function.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-hidden.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/rerep-invalid.gown"),
            7,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/rerep-limit.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-literal.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-mapper.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rerep-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/rerep-mutable.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-receiver.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/rerep-repl.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-ret.gown"),
            4,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/rerep-share.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-store.gown"),
            5,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/rerep-view.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/rerep-write.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/rerep-wrong.gown"),
            7,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
