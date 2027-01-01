use gownc::{check, check_with_loader, emit_llvm_with_loader, Options, PackageLoader};

struct Assets;

impl PackageLoader for Assets {
    fn load(&mut self, _: &str) -> Result<&str, String> {
        Err("unexpected package".into())
    }

    fn load_asset(&mut self, package: Option<&str>, name: &str) -> Result<Vec<u8>, String> {
        assert_eq!(package, None);
        match name {
            "embed-source.txt" => Ok(b"abc".to_vec()),
            "embed-data/raw.bin" => Ok(vec![0, 255, 65, 66]),
            "embed-data/a note.txt" => Ok("hello ☃".as_bytes().to_vec()),
            _ => Err("file does not exist".into()),
        }
    }
}

#[test]
fn directives_types_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/emb-assigned.gown"),
            6,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/emb-bounds.gown"),
            6,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/emb-empty.gown"),
            3,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/emb-import.gown"),
            3,
            "E101",
        ),
        (include_str!("../../../tests/fail/emb-loan.gown"), 6, "E102"),
        (
            include_str!("../../../tests/fail/emb-local.gown"),
            7,
            "E002",
        ),
        (
            include_str!("../../../tests/fail/emb-missing.gown"),
            3,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/emb-multi.gown"),
            3,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/emb-private.gown"),
            6,
            "E101",
        ),
        (include_str!("../../../tests/fail/emb-root.gown"), 3, "E101"),
        (
            include_str!("../../../tests/fail/emb-traversal.gown"),
            3,
            "E101",
        ),
        (include_str!("../../../tests/fail/emb-type.gown"), 4, "E102"),
    ] {
        let error = check_with_loader(src, Options::default(), &[], Some(&mut Assets)).unwrap_err();
        assert_eq!(
            (error.diagnostic.span.line, error.diagnostic.code),
            (line, code),
            "{src}"
        );
        assert_eq!(
            emit_llvm_with_loader(src, Options::default(), &[], Some(&mut Assets)).unwrap_err(),
            error
        );
    }
}

#[test]
fn embedded_tables_are_shared_without_runtime_file_access() {
    let src = include_str!("../../../tests/pass/go-embedded.gown");
    let ir = emit_llvm_with_loader(src, Options::default(), &[], Some(&mut Assets)).unwrap();
    assert_eq!(
        ir.matches(".names = private constant [2 x %buf]").count(),
        1
    );
    assert!(ir.contains("\\00\\FF\\41\\42"));
    assert!(!ir.contains("@fopen("));
    assert_eq!(check(src).unwrap_err().code, "E101");
}

#[test]
fn blank_embed_import_requires_valid_text_and_a_provider() {
    let src = "package main\nimport _ \"embed\"\n//go:embed embed-data/raw.bin\nvar item string\nfunc main() { println(len(item)) }";
    let err = check_with_loader(src, Options::default(), &[], Some(&mut Assets)).unwrap_err();
    assert_eq!(err.diagnostic.code, "E102");
    check_with_loader(
        &src.replace("item string", "item []byte"),
        Options::default(),
        &[],
        Some(&mut Assets),
    )
    .unwrap();
    assert_eq!(
        check(&src.replace("embed-data/raw.bin", "../x"))
            .unwrap_err()
            .code,
        "E101"
    );
}
