// Copyright 2026 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../src/llvm/scheduler/LICENSE and ../src/llvm/scheduler/PATENTS.
//
// Adapted from go1.27.5 src/internal/types/testdata/spec/structLits.go.
use gownc::{check, check_with_packages, emit_llvm, emit_llvm_with_packages, Options, Package};

const PREFIX: &str = "package main
type D struct { X, Y int }
type C struct { D }
type B struct { C }
type A struct { B; C }
";

fn reject(text: &str, code: &str) -> gownc::Diagnostic {
    let d = check(text).expect_err(text);
    assert_eq!(d.code, code, "{d}");
    assert_eq!(d, emit_llvm(text).unwrap_err());
    d
}

#[test]
fn shallowest_path_wins_and_overlapping_keys_note_the_first_use() {
    // A.C.D.X is shallower than A.B.C.D.X. B can still be initialized.
    for fields in ["B: B{}, X: 1, Y: 2", "X: 1, B: B{}", "D: D{Y: 2}"] {
        let src = format!("{PREFIX}func main() {{ a := A{{{fields}}} }}");
        emit_llvm(&src).unwrap();
    }
    for (first, second) in [
        ("X: 1", "X: 2"),
        ("C: C{}", "X: 1"),
        ("X: 1", "C: C{}"),
        ("D: D{}", "Y: 1"),
        ("X: 1", "D: D{}"),
    ] {
        let src = format!("{PREFIX}func main() {{ a := A{{\n    {first},\n    {second},\n}} }}");
        let d = reject(&src, "E101");
        assert_eq!((d.span.line, d.span.column), (8, 5));
        assert_eq!((d.related[0].0.line, d.related[0].0.column), (7, 5));
    }
    let ambiguous = format!("{PREFIX}type Other struct {{ D }}\ntype Both struct {{ C; Other }}\nfunc main() {{ x := Both{{X: 1}} }}");
    assert!(reject(&ambiguous, "E101").message.contains("ambiguous"));
    let direct = ambiguous.replace("C; Other", "C; Other; X int");
    emit_llvm(&direct).unwrap();
    let named =
        format!("{PREFIX}type Named struct {{ Child D }}\nfunc main() {{ x := Named{{X: 1}} }}");
    reject(&named.replace("X, Y int", "X, Y int; Data []byte"), "E101");
}

#[test]
fn a_promoted_key_cannot_bypass_import_visibility() {
    let packages = [Package {
        path: "demo/packet",
        source: "package packet\ntype Body struct { Visible int; hidden int }\ntype Frame struct { Body }",
    }];
    let src =
        "package main\nimport \"demo/packet\"\nfunc main() { f := packet.Frame{Visible: 42} }";
    let opt = Options::default();
    emit_llvm_with_packages(src, opt, &packages).unwrap();
    let src = src.replace("Visible", "hidden");
    let d = check_with_packages(&src, opt, &packages).unwrap_err();
    assert_eq!(
        d,
        emit_llvm_with_packages(&src, opt, &packages).unwrap_err()
    );
    assert_eq!(d.package, None);
    assert_eq!(d.diagnostic.code, "E101");
    assert!(d.diagnostic.message.contains("private"));
}

#[test]
fn promoted_moves_and_native_offsets_follow_the_existing_layout() {
    let src = include_str!("../../../tests/pass/promoted.gown");
    emit_llvm(src).unwrap();
    let moved = include_str!("../../../tests/fail/promoted-moved.gown");
    assert_eq!(reject(moved, "E204").span.line, 9);
    let native = "package main
@repr(C) type Tag struct { N uint32 }
@repr(C) type Frame struct { Head byte; Tag }
func main() { f := Frame{N: 42}; println(unsafe.Offsetof(f.Tag)) }";
    emit_llvm(native).unwrap();
    let interleaved = src.replace("End: mark(4)", "End: len(data)");
    reject(&interleaved, "E204");
}
