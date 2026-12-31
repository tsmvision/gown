use gownc::{check, emit_llvm};

fn reject(expr: &str, code: &str) {
    let program = format!("package main\nfunc main() {{ println({expr}) }}");
    let d = check(&program).unwrap_err();
    assert_eq!(d.code, code, "{expr}: {d}");
    assert_eq!(emit_llvm(&program).unwrap_err(), d);
}

#[test]
fn bits_have_go_precedence_and_shifts_never_pass_an_oversized_count_to_llvm() {
    let program = include_str!("../../../examples/bits.gown");
    let ir = emit_llvm(program).unwrap();
    for op in [
        "and i64", "or i64", "xor i32", "ashr i64", "lshr i32", "shl i32", "shl i64",
    ] {
        assert!(ir.contains(op), "{op}");
    }
    assert!(ir.contains("icmp slt i64") && ir.contains("%safe.shift"));
    assert!(ir.contains("call void @llvm.trap()"));
    check(
        "package main\nfunc main(){ x := 7; p := &x; println(*p &^ 1); println(x << uint32(4)) }",
    )
    .unwrap();
}

#[test]
fn shift_counts_and_constant_widths_are_checked_before_emission() {
    for x in ["1 << -1", "uint32(3) >> -1"] {
        reject(x, "E108");
    }
    for x in ["1 << 63", "1 << 64", "uint32(1) << 32", "uint32(3) << 31"] {
        reject(x, "E106");
    }
    for x in ["^true", "true & false", "false << 1", "1 >> true"] {
        reject(x, "E102");
    }
    let negative = include_str!("../../../tests/fail/negative-shift.gown");
    let error = check(negative).unwrap_err();
    assert_eq!(error.code, "E108");
    assert_eq!(error, emit_llvm(negative).unwrap_err());
    let invalid = "package main\nconst N = 1 >> -1\nfunc main() {}";
    assert_eq!(check(invalid).unwrap_err().code, "E108");
    let literal = "package main\nconst low = -1 << 63\nconst b = ^uint32(1) &^ uint32(2)\nfunc main(){println(low); println(b)}";
    check(literal).unwrap();
}

#[test]
fn folded_shifts_keep_bounds_and_zero_checks() {
    for source in [
        "n := 1; println(1 / (n << 64))",
        "n := uint32(4294967295); println(1 / int(n >> 32))",
        "n := 3; println(1 / (n &^ 3))",
        "n := -1; println(1 / ((n >> 70) + 1))",
    ] {
        let program = format!("package main\nfunc main() {{ {source} }}");
        assert_eq!(check(&program).unwrap_err().code, "E107", "{source}");
    }
}

#[test]
fn updates_share_the_checked_expression_path_and_keep_single_evaluation() {
    let program = include_str!("../../../tests/pass/go-assign.gown");
    let ir = emit_llvm(program).unwrap();
    assert_eq!(ir.matches("call i64 @gown.index(").count(), 2);
    assert_eq!(ir.matches("call i64 @gown.mask(").count(), 1);
    let src = "package main\nfunc main(){a:=[1]int{3};a[0]&^=(2);a[0]<<=1;a[0]>>=1;a[0]+=-1}";
    let formatted = gownc::format_files(&[src]).unwrap();
    for item in ["a[0] &^= (2)", "a[0] <<= 1", "a[0] >>= 1", "a[0] += -1"] {
        assert!(formatted[0].contains(item), "{item}: {formatted:?}");
    }
    check(&formatted[0]).unwrap();
    assert_eq!(gownc::format_files(&[&formatted[0]]).unwrap(), formatted);
    check("package main\nfunc main(){ x := 3; go func(){ y := 2; y += x; println(y) }() }")
        .unwrap();
}

#[test]
fn invalid_updates_fail_before_emission() {
    let shared = include_str!("../../../tests/fail/assign-shared.gown");
    let d = check(shared).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E202", 4));
    assert_eq!(emit_llvm(shared).unwrap_err(), d);
    for (body, code) in [
        ("i := 0; j := 1; i, j += 1", "E002"),
        ("i := 0; i += 1, 2", "E002"),
        ("i := 0; i + = 1", "E002"),
        ("i := 0; println(i += 1)", "E002"),
        ("i := 0; i += true", "E102"),
        ("i := 0; i += uint32(1)", "E102"),
        ("b := false; b |= true", "E102"),
        ("f := 0.5; f %= 2", "E102"),
        ("var m map[int]string; m[1] += 1", "E102"),
        ("a := [1]int{0}; a[1] <<= 2", "E104"),
        ("i := 0; i /= 0", "E107"),
        ("var m map[int]int; m[1] %= 0", "E107"),
        ("var b uint8; b <<= -1", "E108"),
        ("s := \"abc\"; s[0] += 1", "E202"),
        (
            "var m map[string]int; k := \"a\"; m[k] += 2; println(k)",
            "E204",
        ),
        ("x := 1; p := &x; go func(){ y := 0; y += *p }()", "E207"),
    ] {
        let src = format!("package main\nfunc main() {{ {body} }}");
        let d = check(&src).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
}
