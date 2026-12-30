use gownc::{check, emit_llvm};

fn rejects(src: &str, code: &str, line: usize) {
    let d = check(src).unwrap_err();
    assert_eq!(d, emit_llvm(src).unwrap_err());
    assert_eq!((d.code, d.span.line), (code, line), "{src}: {d}");
    if code == "E107" {
        assert!(d.message.contains("zero") && d.help.unwrap().contains("nonzero"));
    }
}

#[test]
fn quotient_and_remainder_have_product_precedence() {
    let ir = emit_llvm(
        r#"package main
const Min = -9223372036854775807 - 1
const Zero = Min % -1
func calc() int { return 2 + 27 / 4 * 5 % 8 - 10 % 3 + Zero }
func other() int { return -17 / 5 + -17 % 5 }
func word() uint32 { return uint32(4294967295) / 2 % 11 }
func main() { println(4 / // continue after division
2) }"#,
    )
    .unwrap();
    assert!(ir.contains("ret i64 7"));
    assert!(ir.contains("ret i64 -5"));
    assert!(ir.contains(&format!("ret i32 {}", (u32::MAX / 2) % 11)));
    rejects(
        "package main\nconst Min = -9223372036854775807 - 1\nconst Bad = Min / -1\nfunc main() {}",
        "E106",
        3,
    );
    rejects(
        "package main\nfunc main() { println(true % false) }",
        "E102",
        2,
    );
    rejects(
        "package main\nfunc main() { n := 4; var d uint32 = 2; println(n / d) }",
        "E102",
        2,
    );
}

#[test]
fn reject_all_proven_zero_divisors_before_generating_ir() {
    for (file, line, column) in [
        (include_str!("../../../tests/fail/divide-zero.gown"), 5, 13),
        (
            include_str!("../../../tests/fail/remainder-zero.gown"),
            4,
            23,
        ),
    ] {
        rejects(file, "E107", line);
        assert_eq!(check(file).unwrap_err().span.column, column);
    }
    for op in ["/", "%"] {
        for d in ["0", "(3 - 3)", "d", "row[0]", "len(empty)"] {
            let src = format!("package main\nfunc f(n int) int {{\n var d int; var row [2]int; var empty []int\n return n {op} {d}\n}}\nfunc main() {{}}");
            rejects(&src, "E107", 4);
        }
        let src = format!("package main\nfunc f(n uint32) uint32 {{ var d uint32; return n {op} d }}\nfunc main() {{}}");
        rejects(&src, "E107", 2);
    }
    rejects(
        "package main\nconst (\n A = 1 / (1 - iota)\n B\n)\nfunc main() {}",
        "E107",
        4,
    );
    rejects(
        "package main\nfunc main() { var a [2]int; n := 8; println(a[n / 4]) }",
        "E104",
        2,
    );
    rejects(
        "package main\nfunc main() { var a [2]int; n := -5; println(a[n % 2]) }",
        "E104",
        2,
    );
}

#[test]
fn dataflow_waits_for_all_incoming_edges_and_keeps_runtime_checks() {
    let src = r#"package main
func ratio(n int, ok bool) int {
    var d int
    if ok { d = 2 }
    return n / d
}
func main() { println(ratio(8, true)) }"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @llvm.trap()") && ir.contains("sdiv i64"));
    rejects(&src.replace("d = 2", "d = 0"), "E107", 5);
    let ir = emit_llvm(include_str!("../../../examples/division.gown")).unwrap();
    for kind in ["sdiv i64", "srem i64", "udiv i32", "urem i32"] {
        assert!(ir.contains(kind), "{kind}");
    }
}
