// Copyright 2026 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../src/llvm/scheduler/LICENSE and ../src/llvm/scheduler/PATENTS.
// Adapted from Go 1.27.5 src/internal/types/testdata/spec/methods.go.
use gownc::{check, check_with_packages, emit_llvm, emit_llvm_with_packages, Options, Package};

fn reject(src: &str, code: &str) -> gownc::Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{d}");
    assert_eq!(d, emit_llvm(src).unwrap_err());
    d
}

#[test]
fn concrete_receivers_share_instances_within_their_own_type() {
    let src = include_str!("../../../tests/pass/generic-method.gown");
    let ir = emit_llvm(src).unwrap();
    for (kind, width) in [("int", "i64"), ("uint32", "i32")] {
        let symbol = format!("define internal {width} @gown.method.0.Pick.{kind}(");
        assert_eq!(ir.matches(&symbol).count(), 1, "{symbol}");
    }
    let main = ir
        .split("define i32 @main()")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert_eq!(main.matches("call i64 @gown.method.0.Pick.int(").count(), 2);
    let both = "package main
type A struct { X int }
type B struct { Y int }
func Pick[T int](x T) T { return x }
func (a &A) Pick[T int](x T) T { return x }
func (b &B) Pick[T bool](x T) T { return x }
func main() { var a A; var b B; if b.Pick(true) { println(a.Pick(Pick(42))) } }";
    emit_llvm(both).unwrap();
    reject(&both.replace("b.Pick(true)", "b.Pick(1)"), "E102");
}

#[test]
fn infer_from_callbacks_and_keep_mutation_explicit_after_inference() {
    let src = "package main
type Cell struct { Count int }
func (c &Cell) Run[T int | uint32](f func(T) T) T { var x T; return f(x) }
func (c &mut Cell) Write[T any](x T, dest &mut T) { *dest = x; c.Count++ }
func twice(n int) int { return n+n }
func main() { var c Cell; var n int; c.Write(42, &mut n); println(c.Run(twice)) }";
    emit_llvm(src).unwrap();
    for name in ["Write", "Write[int]"] {
        reject(
            &src.replace("Write(42, &mut n)", &format!("{name}(42, n)")),
            "E203",
        );
    }
    let generic = "package main
type Pair[A int | uint32] struct { Item A }
func (p &Pair[A]) Keep[B int | uint32](b B) B { return b }
func main() { var p Pair[int]; println(p.Keep(uint32(42))) }";
    emit_llvm(generic).unwrap();
    reject(&generic.replace("Keep[B ", "Keep[A "), "E101");
}

#[test]
fn constraints_inference_and_permissions_fail_before_emission() {
    let wrong = include_str!("../../../tests/fail/method-constraint.gown");
    for call in ["Pick[bool](true)", "Pick(true)"] {
        let d = reject(&wrong.replace("Pick[bool](true)", call), "E102");
        assert_eq!((d.span.line, d.related[0].0.line), (8, 4));
        assert!(d.message.contains("b.Pick"));
    }
    let unresolved = include_str!("../../../tests/fail/method-inference.gown");
    assert!(reject(unresolved, "E102").message.contains("argument 1"));
    let interface = include_str!("../../../tests/fail/method-interface.gown");
    assert_eq!(reject(interface, "E102").span.line, 4);
    let borrowed = include_str!("../../../tests/fail/method-borrow.gown");
    let error = reject(borrowed, "E203");
    assert_eq!((error.span.line, error.related[0].0.line), (9, 8));
    let writable = borrowed.replace("shared := &b", "shared := &mut b");
    emit_llvm(&writable).unwrap();
    reject(&borrowed.replace("Pick(42)", "Pick[int](42)"), "E203");
}

#[test]
fn imported_method_domains_keep_their_record_identity() {
    let pkgs = [Package {
        path:"demo/cell",
        source:"package cell\ntype Box struct { N int }\nfunc (b &Box) Pick[T int | uint32](x T) T { return x }",
    }];
    let src = "package main\nimport c \"demo/cell\"\nfunc main() { var b c.Box; println(b.Pick(42)); println(b.Pick[uint32](1)) }";
    let opt = Options::default();
    emit_llvm_with_packages(src, opt, &pkgs).unwrap();
    let bad = src.replace("Pick(42)", "Pick(true)");
    let d = check_with_packages(&bad, opt, &pkgs).unwrap_err();
    assert_eq!(d, emit_llvm_with_packages(&bad, opt, &pkgs).unwrap_err());
    assert_eq!(d.package, None);
    assert_eq!(d.diagnostic.code, "E102");
    assert_eq!(d.diagnostic.related[0].0.line, 3);
}
