use gownc::{doc_files, emit_debug_files, emit_llvm, Options};

#[test]
fn describe_only_the_exported_api() {
    let files=["package api\n// Head returns a view.\nfunc Head(data &[]int) &[]int { return data[:1] }\nfunc internal(){}\ntype Data struct { A, private, B int }",
        "package api\nfunc (d &mut Data) Update(n int){ d.A=n }\nfunc (d &Data) hidden() int { return d.A }"];
    let doc = doc_files(&files, Options::default(), &[], None).unwrap();
    for text in [
        "package api",
        "// Head returns a view.",
        "func Head(data &[]int) &[]int",
        "result borrows from data",
        "A int",
        "B int",
        "d: exclusive borrow",
        "n: by value",
    ] {
        assert!(doc.contains(text), "{text} in {doc}");
    }
    for text in ["internal", "private", "hidden", "d.A", "data[:1]"] {
        assert!(!doc.contains(text), "{doc}");
    }
}

#[test]
fn checked_failures_cannot_generate_documentation_or_debug_info() {
    let src = include_str!("../../../tests/fail/moved.gown");
    let err = emit_llvm(src).unwrap_err();
    assert_eq!(
        doc_files(&[src], Options::default(), &[], None)
            .unwrap_err()
            .diagnostic,
        err
    );
    assert_eq!(
        emit_debug_files(&[("source.gown", src)], Options::default(), &[], None)
            .unwrap_err()
            .diagnostic,
        err
    );
}

#[test]
fn debug_paths_and_lines_stay_file_relative() {
    let a = "package main\r\nfunc F() int {return 42}\r\n";
    let b = "package main\r\nfunc main(){\r\nprintln(F())\r\n}\r\n";
    let files = [("a.gown", a), ("b\"\\λ.gown", b)];
    let ir = emit_debug_files(&files, Options::default(), &[], None).unwrap();
    assert!(ir.contains("b\\22\\5C\\CE\\BB.gown"));
    let call = ir
        .lines()
        .find(|l| l.contains("call i64 @gown.F("))
        .unwrap();
    let (_, loc) = call.split_once("!dbg ").unwrap();
    assert!(ir.contains(&format!("{loc} = !DILocation(line: 3, column: 9,")));
    assert!(!emit_llvm("package main\nfunc main(){}")
        .unwrap()
        .contains("!dbg"));
}
