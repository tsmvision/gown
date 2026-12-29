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
