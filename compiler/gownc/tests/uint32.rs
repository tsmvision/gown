use gownc::{check, emit_llvm, emit_llvm_with, Options, Profile, Target};

#[test]
fn scalar_math_preserves_the_unsigned_width() {
    let ir = emit_llvm(include_str!("../../../tests/pass/uint32.gown")).unwrap();
    for pattern in [
        "[2 x i32]",
        "add i32",
        "sub i32",
        "icmp ugt i32",
        "zext i32",
        "define internal i32 @gown.Id.uint32(",
    ] {
        assert!(ir.contains(pattern), "{pattern}");
    }
    for line in ir.lines().filter(|s| s.contains("load i32,")) {
        assert!(line.contains("align 4"), "{line}");
    }
    assert!(!ir.contains("@calloc"));
}

#[test]
fn widths_are_checked_at_assignments_and_calls() {
    for (body, code) in [
        ("var n uint32 = 4294967296", "E102"),
        ("var n uint32 = -1", "E102"),
        ("var a uint32; b := 1; a = b", "E102"),
        ("var a uint32; b := 1; println(b+a)", "E102"),
        ("var a uint32; var b int = a", "E102"),
        ("var a uint32; println(a+4294967296)", "E102"),
        ("var a uint32; println(4294967296+a)", "E102"),
        ("n := 1; bump(&mut n)", "E102"),
        ("a := [1]uint32{4294967296}", "E102"),
        ("var a [1]uint32; a[1] = 0", "E104"),
        ("var a [1]uint32; r := &a[0]; a[0]++; println(*r)", "E201"),
    ] {
        let src =
            format!("package main\nfunc bump(x &mut uint32) {{ *x++ }}\nfunc main() {{ {body} }}");
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, code, "{body}: {err}");
        assert_eq!(emit_llvm(&src).unwrap_err().to_string(), err.to_string());
    }
}

#[test]
fn cortex_export_uses_i32_without_runtime_dependencies() {
    let options = Options {
        library: true,
        target: Target::CortexM4,
        profile: Profile::Core,
        ..Options::default()
    };
    let src = r#"package core
export "C" func next(n uint32) uint32 {
    return 1 + n
}"#;
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("define i32 @next(i32 %a0)"));
    assert!(ir.contains("ret i32"));
    assert!(!ir.contains("call "));
}

#[test]
fn narrowing_guards_the_value_before_truncation_in_core() {
    let source = include_str!("../../../tests/platform/conversions.gown");
    for target in [Target::Host, Target::CortexM4] {
        let options = Options {
            library: true,
            target,
            profile: Profile::Core,
            ..Options::default()
        };
        let ir = emit_llvm_with(source, options).unwrap();
        assert!(ir.find("icmp ule i64").unwrap() < ir.find("trunc i64").unwrap());
        assert!(ir.contains("4294967295") && ir.contains("zext i32"));
        assert_eq!(ir.matches("call void @llvm.trap()").count(), 1);
        assert!(!ir.contains("@calloc"));
    }
    let src = "package main\nfunc next(n &mut int) int { *n++; return *n }\nfunc main() { var n int; println(int64(uint32(next(&mut n)))) }";
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.next(").count(), 1);
}

#[test]
fn conversions_use_the_same_limits_in_constants_and_on_all_paths() {
    let known = include_str!("../../../tests/fail/narrow-known.gown");
    let d = check(known).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E105", 6, 10));
    assert!(d.message.contains("4294967296"));
    assert_eq!(d, emit_llvm(known).unwrap_err());
    let lit = include_str!("../../../tests/fail/narrow-negative.gown");
    assert_eq!(check(lit).unwrap_err().code, "E102");
    let program =
        |body: &str| format!("package main\nfunc test(ok bool) {{ {body} }}\nfunc main() {{}}");
    for (body, code) in [
        ("n := uint32(4294967296)", "E102"),
        ("n := uint32(true)", "E102"),
        ("n := int(false)", "E102"),
        ("n := int64(\"data\")", "E102"),
        ("n := uint32(2, 3)", "E002"),
        ("n := uint32()", "E002"),
        ("n := uint32(0) - 1", "E106"),
        ("n := uint32(4294967295) + 1", "E106"),
        (
            "n := 1; if ok { n = -1 } else { n = -1 }; word := uint32(n)",
            "E105",
        ),
        ("n := 4; var a [4]int; a[int(uint32(n))]++", "E104"),
    ] {
        let src = program(body);
        let e = check(&src).expect_err(body);
        assert_eq!(e.code, code, "{e}: {body}");
        assert_eq!(e, emit_llvm(&src).unwrap_err());
    }
    check(&program("n := -1; if ok { n = 0 }; word := uint32(n)")).unwrap();
    check("package main\nconst Word = uint32(2)\nconst Size = Word + 1\nfunc main() { var a [Size]uint32; a[Word] = Word + 1 }").unwrap();
    for (expr, code) in [
        ("uint32(4294967295) + 1", "E106"),
        ("uint32(0) - 1", "E106"),
        ("uint32(-1)", "E102"),
        ("uint32(false)", "E102"),
    ] {
        let src = format!("package main\nconst N = {expr}\nfunc main() {{}}");
        let e = check(&src).unwrap_err();
        assert_eq!(e.code, code, "{expr}");
        assert_eq!(emit_llvm(&src).unwrap_err(), e);
    }
}
