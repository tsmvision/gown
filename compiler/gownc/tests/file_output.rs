use gownc::{check, check_with, emit_llvm, Options, Profile};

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
