use gownc::{check, emit_llvm};

#[test]
fn generic_calls_are_checked_and_specialized() {
    let source = include_str!("../../../examples/packages.gown");
    let ir = emit_llvm(source).unwrap();
    assert_eq!(ir.matches("define internal i64 @gown.Min.int(").count(), 1);
    assert_eq!(ir.matches("call i64 @gown.Min.int(").count(), 2);
    for (a, b, code) in [
        ("Min(a[0], b[1])", "Min(true, false)", "E102"),
        ("Min(a[0], b[1])", "Min(2, true)", "E102"),
        ("Min[int](a[0], b[0])", "Min[int](a[0], true)", "E102"),
        ("slices.Sort(&mut b)", "slices.Sort(b)", "E203"),
        ("slices.Sort(&mut b)", "slices.Missing(b)", "E101"),
        ("\"cmp\"", "\"missing\"", "E101"),
        ("\"cmp\"", "\"slices\"", "E101"),
    ] {
        let s = source.replace(a, b);
        assert_eq!(check(&s).unwrap_err().code, code, "{s}");
        assert_eq!(emit_llvm(&s).unwrap_err().code, code);
    }
}
#[test]
fn multiple_assignment_is_checked_before_stores() {
    check("package main\nfunc main(){ a := 1; b := 2; a,b = b,a }").unwrap();
    for p in ["a,b = a", "a,b = a,true", "a,b = a,b,a"] {
        let s = format!("package main\nfunc main(){{ a := 1; b := 2; {p} }}");
        assert_eq!(check(&s).unwrap_err().code, "E102");
    }
}

fn generic_error(source: &str, code: &str) {
    let e = check(source).expect_err(source);
    assert_eq!(e.code, code, "{source}: {e}");
    assert_eq!(emit_llvm(source).unwrap_err(), e);
}

#[test]
fn scalar_specializations_preserve_borrow_modes() {
    let src = include_str!("../../../examples/generic-borrows.gown");
    let ir = emit_llvm(src).unwrap();
    for signature in [
        "void @gown.Swap.bool(ptr %a0, ptr %a1)",
        "i64 @gown.Equal.int(ptr %a0, ptr %a1)",
        "void @gown.Raise.uint32(ptr %a0, i32 %a1)",
    ] {
        assert!(ir.contains(signature), "{signature}");
    }
    for (from, to, code) in [
        ("Swap(&mut a, &mut b)", "Swap(&mut a, &mut a)", "E201"),
        ("Swap(&mut a, &mut b)", "Swap(a, &mut b)", "E203"),
        ("Swap(&mut a, &mut b)", "Swap(&mut a, &mut missing)", "E101"),
        ("Swap(&mut a, &mut b)", "r := &a; Swap(r, &mut b)", "E203"),
        (
            "Swap(&mut a, &mut b)",
            "r := &a; Swap(&mut a, &mut b); println(*r)",
            "E201",
        ),
        ("Swap(&mut yes, &mut no)", "Swap(&mut yes, &mut a)", "E102"),
        ("Raise(&mut b, 42)", "Raise(&mut b, true)", "E102"),
        ("Raise(&mut b, 42)", "Raise[bool](&mut b, true)", "E102"),
        ("Raise(&mut b, 42)", "go Raise(&mut b, 42)", "E207"),
        ("Equal(a, b)", "Equal(&mut a, b)", "E102"),
        ("*a == *b", "*a < *b", "E102"),
        ("a, b &mut T", "a, b &T", "E202"),
    ] {
        generic_error(&src.replace(from, to), code);
    }
    check(&src.replace("Equal(a, b)", "Equal(a, a)")).unwrap();
}

#[test]
fn generic_inference_evaluates_indices_once() {
    let src = include_str!("../../../tests/pass/generic-indices.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 2);
    assert_eq!(ir.matches("call i32 @gown.Replace.uint32(").count(), 2);
    assert!(!ir.contains("@calloc"));
    generic_error(&src.replace("words[Index(&mut count)]", "words[2]"), "E104");
    generic_error(
        include_str!("../../../tests/fail/generic-alias.gown"),
        "E201",
    );
}
