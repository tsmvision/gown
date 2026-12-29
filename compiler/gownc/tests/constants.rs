use gownc::{
    check, check_with_packages, emit_llvm, emit_llvm_with, emit_llvm_with_packages, Diagnostic,
    Options, Package, Profile, Target,
};

fn reject(src: &str, code: &str) -> Diagnostic {
    let first = check(src).expect_err(src);
    assert_eq!(first, emit_llvm(src).unwrap_err());
    assert_eq!(first.code, code, "{src}\n{first}");
    first
}

#[test]
fn forward_references_fold_without_storage() {
    let example = include_str!("../../../examples/constants.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("[3 x i64]") && ir.contains("i32 4294967295"));
    for name in ["Size", "Last", "MaxWord", "Enabled"] {
        assert!(!ir.contains(name));
    }
    let src = "package app
const Wide = 4294967295
const Enabled = !false == true
export \"C\" func add(x uint32) uint32 {
    if Enabled { return Wide + x }
    return x + Wide
}";
    let core = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        library: true,
        ..Options::default()
    };
    let ir = emit_llvm_with(src, core).unwrap();
    assert!(ir.contains("define i32 @add") && !ir.contains("@calloc"));
}

#[test]
fn cycles_overflow_and_bounds_have_source_diagnostics() {
    let d = reject(include_str!("../../../tests/fail/const-cycle.gown"), "E101");
    assert_eq!(
        (d.span.line, d.span.column, d.related[0].0.line),
        (4, 16, 3)
    );
    assert!(d.message.contains("First") && d.help.is_some());
    let d = reject(include_str!("../../../tests/fail/const-index.gown"), "E104");
    assert_eq!(d.span.line, 7);
    assert!(d.message.contains("index 4") && d.message.contains("length 4"));
    let d = reject(include_str!("../../../tests/fail/const-write.gown"), "E202");
    assert_eq!(d.related[0].0.line, 3);
    for (decl, code) in [
        ("const A = A", "E101"),
        ("const A = Other", "E101"),
        ("const A = 1\nconst A = 2", "E101"),
        ("const A = true\nfunc A() {}", "E101"),
        ("const A = 1\nfunc A[T any](a T) T { return a }", "E101"),
        ("const A = 1\ntype A struct { X int }", "E101"),
        ("const len = 42", "E101"),
        ("const bad = 9223372036854775807 + 1", "E106"),
        ("const n = -9223372036854775807 - 1\nconst bad = -n", "E106"),
        ("const bad = 3037000500 * 3037000500", "E106"),
        ("const A = !0", "E102"),
        ("const A = 1 == true", "E102"),
        ("const A = false < true", "E102"),
        ("const A = f()\nfunc f() int { return 2 }", "E102"),
        ("const A = []int{1}", "E102"),
        ("const A = \"text\"", "E102"),
    ] {
        reject(&format!("package main\n{decl}\nfunc main() {{}}"), code);
    }
}

#[test]
fn constants_cannot_be_borrowed_or_reassigned_and_dimensions_are_checked() {
    let program = |body: &str| format!("package main\nconst N = 2\nfunc main() {{ {body} }}");
    for (body, code) in [
        ("N = 4", "E202"),
        ("N := 4", "E101"),
        ("var N int", "E101"),
        ("p := &N", "E102"),
        ("p := &mut N", "E102"),
        ("var a [false]int", "E102"),
        ("var a [N - 3]int", "E102"),
        ("var a [65535 + N]int", "E102"),
        ("var a [N * 9223372036854775807]int", "E106"),
        ("n := 2; var a [n]int", "E101"),
        ("a := [N]int{0,1,2}", "E104"),
        ("var a [N]int; a[N + 1]++", "E104"),
        ("a := []byte{N * 128}", "E105"),
        ("var word uint32 = -N", "E102"),
    ] {
        reject(&program(body), code);
    }
    check(&program("a := [N - 2]int{}; println(len(a))")).unwrap();
    let nested = format!("var a [{}1]int", "make([".repeat(2000));
    reject(&program(&nested), "E102");
}

#[test]
fn constants_cross_imports_without_leaking_private_names_or_spans() {
    let config = Package {
        path: "demo/config",
        source: "package config\nconst local = 3\nconst Size = local + 1\nfunc Read(a &[Size]int) int { return a[local] }",
    };
    let src = "package main
import c \"demo/config\"
const Last = c.Size - 1
func main() {
    var a [c.Size]int
    a[Last] = c.Size
    println(c.Read(a))
}";
    let opts = Options::default();
    let ir = emit_llvm_with_packages(src, opts, &[config]).unwrap();
    assert!(ir.contains("[4 x i64]"));
    for (from, to, code) in [
        ("c.Size - 1", "c.local", "E101"),
        ("a[Last] = c.Size", "c.Size++", "E202"),
        ("a[Last] = c.Size", "a[c.Size] = 1", "E104"),
    ] {
        let bad = src.replace(from, to);
        let e = check_with_packages(&bad, opts, &[config]).unwrap_err();
        assert_eq!(
            e,
            emit_llvm_with_packages(&bad, opts, &[config]).unwrap_err()
        );
        assert_eq!(e.package, None);
        assert_eq!(e.diagnostic.code, code);
        if code == "E202" {
            assert_eq!(e.diagnostic.related[0].0.line, 2);
        }
    }
}

#[test]
fn long_shared_dependency_chains_use_a_worklist() {
    use std::fmt::Write;
    let mut src = String::from("package main\n");
    for i in 0..5000 {
        writeln!(src, "const N{i} = N{} + N{}", i + 1, i + 1).unwrap();
    }
    src.push_str("const N5000 = 0\nfunc main() { println(N0) }");
    check(&src).unwrap();
    reject(&src.replace("N5000 = 0", "N5000 = N0"), "E101");
}

#[test]
fn grouped_initializers_recompute_with_the_current_ordinal() {
    let example = include_str!("../../../examples/constant-groups.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("[4 x i64]") && !ir.contains("iota"));
    let source = "package main
const ( First = Base + iota; Second; Third; Fourth = iota * 2; _; Sixth )
const ( Start = iota; _; Base = iota )
const Reset = iota
func main() {
    var a [First]int
    var b [Second]int
    var c [Third]int
    var d [Fourth]int
    var e [Sixth]int
    var f [Reset + Start]int
}";
    let ir = emit_llvm(source).unwrap();
    for n in [2, 3, 4, 6, 10, 0] {
        assert!(ir.contains(&format!("alloca [{n} x i64]")), "length {n}");
    }
    check(
        "package main\nconst ()\nconst (_ = iota; _; _; X)\nfunc main() { var a [X]int; a[2]++ }",
    )
    .unwrap();
    check("package main\nconst (A = iota == 0; B)\nfunc main() { if A != B { println(1) } }")
        .unwrap();
}

#[test]
fn invalid_groups_point_to_the_failing_entry() {
    let first = reject(include_str!("../../../tests/fail/const-first.gown"), "E002");
    assert_eq!(first.span.line, 4);
    let repeated = reject(
        include_str!("../../../tests/fail/const-repeat.gown"),
        "E106",
    );
    assert_eq!((repeated.span.line, repeated.related[0].0.line), (5, 4));
    assert!(repeated.related[0].1.contains("iota = 1"));
    for (group, code) in [
        ("const (X = iota; X)", "E101"),
        ("const (iota = 1)", "E101"),
        ("const (A = B; B)", "E101"),
        ("const (A = iota; _ = 9223372036854775807 + iota)", "E106"),
        ("const (_ = true + 1)", "E102"),
        ("const (A = iota; B = !iota)", "E102"),
        ("const (A = iota; B = )", "E002"),
        ("const (A = iota B)", "E002"),
        ("const End = iota\nconst (First)", "E002"),
    ] {
        reject(&format!("package main\n{group}\nfunc main() {{}}"), code);
    }
    reject("package main\nfunc main() { println(iota) }", "E101");
    reject("package main\nfunc main() { var a [iota]int }", "E101");
}

#[test]
fn imported_group_values_keep_definition_ordinals() {
    let package = Package {
        path: "demo/state",
        source: "package state\nconst (Start = iota; _; Limit)",
    };
    let entry = "package main\nimport s \"demo/state\"\nconst (A = s.Limit + iota; B)\nfunc main() { var a [B]int; a[2]++ }";
    let opts = Options::default();
    let ir = emit_llvm_with_packages(entry, opts, &[package]).unwrap();
    assert!(ir.contains("[3 x i64]"));
    let bad = entry.replace("a[2]", "a[B]");
    let d = check_with_packages(&bad, opts, &[package]).unwrap_err();
    assert_eq!(
        d,
        emit_llvm_with_packages(&bad, opts, &[package]).unwrap_err()
    );
    assert_eq!(d.diagnostic.code, "E104");
}
