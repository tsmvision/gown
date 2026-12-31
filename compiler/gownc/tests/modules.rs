// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// The duplicate test adapts Go 1.27.5 src/go/ast/filter_test.go.
// See ../src/llvm/scheduler/LICENSE and PATENTS.
use gownc::{check_files, emit_llvm_files, Options, PackageLoader};

#[test]
fn separate_declarations_share_constants_methods_and_generic_domains() {
    let files=[
        "package main\nimport \"slices\"\nfunc init(){println(1)}\nfunc(b &Box[T]) Value() T{return b.N}",
        "package main\nimport \"slices\"\nconst N=42\ntype Box[T int] struct{N T}\nfunc init(){println(2)}\nfunc main(){b:=Box[int]{N:N}; println(b.Value())}",
    ];
    let options = Options::default();
    check_files(&files, options, &[], None).unwrap();
    let ir = emit_llvm_files(&files, options, &[], None).unwrap();
    assert!(ir.contains("call void @gown.init.0()"));
    assert_eq!(ir.matches("call void @gown.init.").count(), 2);
    assert_eq!(
        ir.matches("define internal i64 @gown.method.0.Value")
            .count(),
        1
    );
}

#[test]
fn each_file_has_an_independent_end_marker_and_related_locations() {
    let options = Options::default();
    let main = "package main\nfunc main(){}";
    for (other, code) in [
        ("package main\nfunc main(){}", "E101"),
        ("package main\nfunc missing(){", "E002"),
        ("package main\nfunc init(n int){}", "E101"),
        (
            "package main\nfunc run(){ a:=[]byte{1}; b:=a; println(len(a)) }",
            "E204",
        ),
    ] {
        let files = [main, other];
        let err = check_files(&files, options, &[], None).unwrap_err();
        assert_eq!(
            emit_llvm_files(&files, options, &[], None).unwrap_err(),
            err
        );
        assert_eq!(err.diagnostic.code, code);
        assert!(err.diagnostic.span.line > gownc::source_lines(main));
    }
    let a = "package data\nconst A=1";
    let b = "package other\nconst B=2";
    let err = check_files(
        &[a, b],
        Options {
            library: true,
            ..options
        },
        &[],
        None,
    )
    .unwrap_err();
    assert_eq!(err.diagnostic.related[0].0.line, 1);
    assert_eq!(err.diagnostic.span.line, gownc::source_lines(a) + 1);
}

struct Group;
impl PackageLoader for Group {
    fn load(&mut self, _: &str) -> Result<&str, String> {
        unreachable!()
    }
    fn load_files(&mut self, path: &str) -> Result<Vec<&str>, String> {
        assert_eq!(path, "demo/math");
        Ok(vec![
            "package math\nfunc init(){println(1)}\nfunc Add(n int) int{return add(n)}",
            "package math\nfunc add(n int) int{return n+1}",
        ])
    }
}

#[test]
fn package_provider_loads_the_complete_set_once() {
    let files = [
        "package main\nimport \"demo/math\"\nfunc main(){println(math.Add(41))}",
        "package main\nimport \"demo/math\"\nfunc init(){println(2)}",
    ];
    let ir = emit_llvm_files(&files, Options::default(), &[], Some(&mut Group)).unwrap();
    assert_eq!(ir.matches("call void @gown.local.0.init.0()").count(), 1);
    assert!(
        ir.find("call void @gown.local.0.init.0()").unwrap()
            < ir.find("call void @gown.init.1()").unwrap()
    );
}

#[test]
fn duplicate_names_are_checked_per_receiver_after_merging_files() {
    let types="package p\ntype t1 struct{}\ntype t2 struct{}\nfunc f1(){}\nfunc f2(){}\nfunc(x &t1) f1(){}\nfunc(x &t1) f2(){}";
    let methods = "package p\nfunc(x &t2) f1(){}\nfunc(x &t2) f2(){}";
    let options = Options {
        library: true,
        ..Options::default()
    };
    check_files(&[types, methods], options, &[], None).unwrap();
    for repeat in [
        "func f1(){}",
        "func(x &mut t1) f1(){}",
        "func(x &mut t2) f2(){}",
    ] {
        let more = format!("{methods}\n{repeat}");
        let files = [types, more.as_str()];
        let d = check_files(&files, options, &[], None).unwrap_err();
        assert_eq!(d.diagnostic.code, "E101");
        assert_eq!(d, emit_llvm_files(&files, options, &[], None).unwrap_err());
    }
}

#[test]
fn a_bundled_record_package_does_not_shift_provider_indices() {
    let source = r#"package main
import ("mime/multipart"; "demo/math")
func main() { var p multipart.Part; println(math.Add(len(p.Header))) }"#;
    let ir = emit_llvm_files(&[source], Options::default(), &[], Some(&mut Group)).unwrap();
    assert!(ir.contains("call i64 @gown.local.0.Add("));
    let bad = source.replace("p.Header", "p.body");
    let e = check_files(&[&bad], Options::default(), &[], Some(&mut Group)).unwrap_err();
    assert_eq!(e.package, None);
    assert_eq!(e.diagnostic.code, "E101");
}
