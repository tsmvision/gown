use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn file_predicates_check_errors_before_emission() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-os-errors.gown")).unwrap();
    for name in ["IsPermission", "IsExist", "IsNotExist"] {
        assert!(ir.contains(&format!("@gown.os.{name}(")));
    }
    assert_eq!(ir.contains("@_get_doserrno("), cfg!(windows));
    let bad = include_str!("../../../tests/fail/os-permission.gown");
    let problem = check(bad).unwrap_err();
    assert_eq!((problem.code, problem.span.line), ("E102", 6));
    assert_eq!(emit_llvm(bad).unwrap_err(), problem);
}

#[test]
fn path_match_keeps_distinct_package_errors_and_rejects_moved_patterns() {
    let app = include_str!("../../../tests/pass/go-path-match.gown");
    let ir = emit_llvm(app).unwrap();
    assert_eq!(ir.matches("@.bad_pattern = private constant").count(), 1);
    assert_eq!(
        ir.matches("@.filepath_bad_pattern = private constant")
            .count(),
        1
    );
    assert!(ir.contains("@gown.filepath.Match("));
    assert!(ir.contains(r#"[24 x i8] c"syntax error in pattern\00""#));
    let bad = include_str!("../../../tests/fail/path-match-moved.gown");
    let problem = check(bad).unwrap_err();
    assert_eq!((problem.code, problem.span.line), ("E204", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), problem);
    for fixture in [
        bad,
        include_str!("../../../tests/fail/path-join-moved.gown"),
    ] {
        let source = fixture.replace("import \"path\"", "import path \"path/filepath\"");
        let problem = check(&source).unwrap_err();
        assert_eq!((problem.code, problem.span.line), ("E204", 8));
        assert_eq!(emit_llvm(&source).unwrap_err(), problem);
    }
}

#[test]
fn host_path_operations_keep_lexical_results_and_borrow_only_the_extension() {
    let app = include_str!("../../../tests/pass/go-filepath.gown");
    let ir = emit_llvm(app).unwrap();
    for op in ["Clean", "Rel", "VolumeName", "SplitList", "Ext"] {
        assert!(ir.contains(&format!("@gown.filepath.{op}(")));
    }
    assert!(!ir.contains("@fopen("));
    let library = r#"package main
import "path/filepath"
func main() { result := filepath.Clean("a/b/..") }"#;
    check_with(
        library,
        Options {
            profile: Profile::Alloc,
            ..Default::default()
        },
    )
    .unwrap();
    let bad = include_str!("../../../tests/fail/filepath-loan.gown");
    let problem = check(bad).unwrap_err();
    assert_eq!((problem.code, problem.span.line), ("E201", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), problem);
    check(&bad.replace("filepath.Ext", "filepath.Base")).unwrap();
    let alias = bad
        .replace("import \"", "import fp \"")
        .replace("filepath.Ext(name)", "fp.Separator");
    assert!(emit_llvm(&alias).is_ok());
}

#[test]
fn copying_and_writing_use_checked_streams() {
    let app = include_str!("../../../examples/copy-file.gown");
    let ir = emit_llvm(app).unwrap();
    for op in [
        "@gown.os.Create(",
        "@gown.os.File.Write",
        "@gown.io.CopyBuffer(",
        "@gown.path.Clean(",
        "@fwrite(",
        "@fclose(",
    ] {
        assert!(ir.contains(op), "{op}");
    }
    for profile in [Profile::Core, Profile::Alloc] {
        assert_eq!(
            check_with(
                app,
                Options {
                    profile,
                    ..Default::default()
                }
            )
            .unwrap_err()
            .code,
            "E302"
        );
    }
}

#[test]
fn file_writers_require_exclusive_access_and_readable_payloads() {
    for (body, code) in [
        ("f.Close(); f.Write(data)", "E204"),
        ("g:=f; f.Write(data)", "E204"),
        ("w:=&mut f; f.Close(); w.Write(data)", "E201"),
        ("io.Copy(&mut f,&mut f)", "E201"),
        ("f.Write(7)", "E102"),
        ("defer f.Close(); f.Close()", "E206"),
    ] {
        let src=format!("package main\nimport (\"os\"; \"io\")\nfunc main(){{f,err:=os.Create(\"out\"); data:=[]byte{{1}}; {body} }}");
        let d = check(&src).unwrap_err();
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
}

#[test]
fn reserve_runtime_symbols_and_keep_raw_path_conversion_private() {
    for symbol in ["fwrite", "_fdopen", "fdopen", "_open", "open", "_close"] {
        let src = format!("package main\nextern \"C\" {{ func {symbol}() int }}\nfunc main(){{}}");
        assert_eq!(check(&src).unwrap_err().code, "E301", "{symbol}");
    }
    let src =
        "package main\nimport \"path\"\nfunc main(){data:=[]byte{255}; text:=path.pathText(data)}";
    assert_eq!(check(src).unwrap_err().code, "E101");
}
