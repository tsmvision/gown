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
