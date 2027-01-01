use gownc::{check, emit_llvm, emit_llvm_with, format_files, Options, Profile};

fn reject(src: &str, code: &str) -> gownc::Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    d
}

#[test]
fn raw_access_uses_the_original_width_and_normal_scope() {
    let src = include_str!("../../../tests/pass/raw-word.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("load i32") && ir.contains("store i32"));
    let formatted = format_files(&[src]).unwrap();
    check(&formatted[0]).unwrap();
    assert_eq!(formatted, format_files(&[&formatted[0]]).unwrap());

    let src = "package word\nfunc read(v uint32) uint32 { unsafe { return *unsafe.Pointer(&v) } }";
    let ir = emit_llvm_with(
        src,
        Options {
            library: true,
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(!ir.contains("@malloc") && !ir.contains("@calloc"));
    let nested = "package main\nfunc main() { x := 0; unsafe { unsafe { *unsafe.Pointer(&mut x)++ }; *unsafe.Pointer(&mut x)++ } }";
    emit_llvm(nested).unwrap();
}

#[test]
fn raw_permission_stops_at_the_block_and_at_each_new_function() {
    for (src, line) in [
        (include_str!("../../../tests/fail/raw-outside.gown"), 8),
        (include_str!("../../../tests/fail/raw-nested.gown"), 7),
    ] {
        let d = reject(src, "E304");
        assert_eq!(d.span.line, line);
        assert!(d.help.unwrap().contains("unsafe"));
    }
    let worker = include_str!("../../../tests/fail/raw-nested.gown").replace(
        "println(*unsafe.Pointer(&word))",
        "unsafe { println(*unsafe.Pointer(&word)) }",
    );
    check(&worker).unwrap();
    reject(
        "package main\nfunc main() { var x int; *unsafe.Pointer(&mut x) = 1 }",
        "E304",
    );
    reject(
        "package main\nfunc main() { unsafe { x := 0 }; println(x) }",
        "E101",
    );
}

#[test]
fn scope_does_not_disable_ownership_or_exclusivity() {
    for (body, code) in [
        ("*unsafe.Pointer(&word) = 1", "E202"),
        ("p := unsafe.Pointer(&word)", "E205"),
        (
            "r := &word; *unsafe.Pointer(&mut word) = 1; println(*r)",
            "E201",
        ),
        (
            "r := &mut word; println(*unsafe.Pointer(&word)); *r++",
            "E201",
        ),
        ("r := &word; println(*unsafe.Pointer(&r))", "E304"),
        ("data := []byte{1}; println(*unsafe.Pointer(&data))", "E304"),
        ("data := []byte{1}; other := data; println(data[0])", "E204"),
    ] {
        reject(
            &format!("package main\nfunc main() {{ word := 0; unsafe {{ {body} }} }}"),
            code,
        );
    }
    reject("package main\nfunc bad() int { word := 0; unsafe { return unsafe.Pointer(&word) } }\nfunc main() {}", "E205");
    let good = "package main\nfunc main() { word := 0; r := &word; println(*r); unsafe { *unsafe.Pointer(&mut word)++ } }";
    emit_llvm(good).unwrap();
}
