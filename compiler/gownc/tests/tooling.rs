use gownc::{emit_test, format_files, test_cases, Options};

#[test]
fn formatting_keeps_comments_literals_and_newlines() {
    let unit="package main\n// preface\nfunc  main(){\n s:=\"a // b\"   // literal\n println(s)\n a:=1\n b:= - -a\n println(b)\n}\n";
    let formatted = format_files(&[unit]).unwrap();
    let text = formatted[0].as_str();
    assert!(text.contains("\ts := \"a // b\" // literal\n"));
    assert!(text.contains("\tb := - -a\n"));
    assert_eq!(format_files(&[text]).unwrap(), formatted);
    assert_eq!(
        gownc::emit_llvm(unit).unwrap(),
        gownc::emit_llvm(text).unwrap()
    );
    let bad = "package main\nfunc bad(){";
    assert!(format_files(&[unit, bad]).is_err());
}

#[test]
fn lowercase_helpers_are_not_discovered() {
    let source="package tests\nimport h \"testing\"\nfunc Test(t &mut h.T){}\nfunc Test2(t &mut h.T){}\nfunc Test_Helper(t &mut h.T){}\nfunc Testword(){}";
    let cases = test_cases(&[source], &[true]).unwrap();
    assert_eq!(
        cases.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["Test", "Test2", "Test_Helper"]
    );
    assert!(test_cases(&[source], &[false]).unwrap().is_empty());
    assert!(test_cases(&[source], &[]).is_err());
    let bad = source.replace("Testword", "TestWord");
    assert_eq!(test_cases(&[&bad], &[true]).unwrap_err().code, "E102");
}

#[test]
fn workers_and_collections_use_the_same_checked_test_entry() {
    let suite = include_str!("../../../examples/checks/check_test.gown");
    let cases = test_cases(&[suite], &[true]).unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let ir = emit_test(&[suite], &case, Options::default(), &[], None).unwrap();
        assert!(ir.contains(&format!("call void @gown.{}(", case.name)));
        assert!(ir.contains("@main()"));
    }
    let bad = suite.replace("t.Check(n == 1)", "go func(){ t.Fail() }()");
    let case = &test_cases(&[&bad], &[true]).unwrap()[0];
    assert_eq!(
        emit_test(&[&bad], case, Options::default(), &[], None)
            .unwrap_err()
            .diagnostic
            .code,
        "E207"
    );
}
