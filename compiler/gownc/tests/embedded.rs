use gownc::{check, check_with_loader, emit_llvm_with_loader, Options, PackageLoader};

struct Assets;

impl PackageLoader for Assets {
    fn load(&mut self, _: &str) -> Result<&str, String> {
        Err("unexpected package".into())
    }

    fn match_assets(
        &mut self,
        package: Option<&str>,
        pattern: &gownc::embed::Pattern,
    ) -> Result<Vec<String>, String> {
        assert_eq!(package, None);
        match pattern.literal() {
            Some("embed-data") => Ok(vec![
                "embed-data/raw.bin".into(),
                "embed-data/a note.txt".into(),
            ]),
            Some(path) => Ok(vec![path.to_owned()]),
            None => Ok(vec!["embed-data/raw.bin".into()]),
        }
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

#[test]
fn check_resolved_names_before_loading_any_bytes() {
    struct Index(&'static [&'static str]);
    impl PackageLoader for Index {
        fn load(&mut self, _: &str) -> Result<&str, String> {
            panic!("unexpected package")
        }

        fn match_assets(
            &mut self,
            _: Option<&str>,
            _: &gownc::embed::Pattern,
        ) -> Result<Vec<String>, String> {
            Ok(self.0.iter().map(|s| s.to_string()).collect())
        }

        fn load_asset(&mut self, _: Option<&str>, _: &str) -> Result<Vec<u8>, String> {
            panic!("attempted read after invalid selection")
        }
    }
    let src =
        "package main\nimport _ \"embed\"\n//go:embed a/*.txt\nvar text string\nfunc main() {}";
    for (mut provider, code) in [
        (Index(&[]), "E101"),
        (Index(&["a/../secret.txt"]), "E101"),
        (Index(&["a/b.txt", "a/.git/data.txt"]), "E101"),
        (Index(&["wrong/b.txt"]), "E101"),
        (Index(&["a/NUL.txt"]), "E101"),
        (Index(&["a/one.txt", "a/two.txt"]), "E102"),
    ] {
        let error =
            check_with_loader(src, Options::default(), &[], Some(&mut provider)).unwrap_err();
        assert_eq!(
            (error.diagnostic.span.line, error.diagnostic.code),
            (3, code)
        );
        assert_eq!(
            emit_llvm_with_loader(src, Options::default(), &[], Some(&mut provider)).unwrap_err(),
            error
        );
    }
}
