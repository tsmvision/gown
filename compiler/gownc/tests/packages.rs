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
