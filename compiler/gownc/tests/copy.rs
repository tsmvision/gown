use gownc::{check, check_with, emit_llvm, emit_llvm_with, Options, Profile};

fn source(body: &str) -> String {
    format!(
        "package main
func view(x &[]int) &[]int {{ return x[:] }}
func main() {{ a := make([]int, 2, 7); b := []int{{3, 4, 5}}; {body} }}"
    )
}

fn reject(body: &str, code: &str) {
    let s = source(body);
    let error = check(&s).expect_err(body);
    assert_eq!(error.code, code, "{body}: {error}");
    assert_eq!(emit_llvm(&s).unwrap_err().to_string(), error.to_string());
}

#[test]
fn copy_borrows_both_arguments_through_last_use() {
    for body in [
        "copy(&mut a, a)",
        "copy(&mut a, &a)",
        "copy(&mut a, a[:])",
        "copy(&mut a, view(a))",
        "v := a[:]; copy(&mut a, v)",
        "r := &a[1]; copy(&mut a, b); println(*r)",
        "p := &mut a; copy(p, a)",
        "p := &mut b; copy(&mut a, b); p[1]++",
    ] {
        reject(body, "E201");
    }
    for body in [
        "v := a[:]; println(len(v)); copy(&mut a, view(b)); a[0]++",
        "p := &mut a; n := copy(p, &b); println(p[n - 1])",
        "v := b[:]; copy(&mut a, v); println(v[2]); b[0]++",
        "r := &b[2]; copy(&mut a, b[:]); println(*r)",
        "copy(&mut a, b); copy(&mut b, a)",
    ] {
        check(&source(body)).unwrap();
    }
}

#[test]
fn copy_requires_disjoint_compatible_buffers() {
    for (body, code) in [
        ("copy(a, b)", "E203"),
        ("v := a[:]; copy(v, b)", "E203"),
        ("copy(&a, b)", "E102"),
        ("copy(&mut a, &mut b)", "E102"),
        ("var c []byte; copy(&mut a, c)", "E102"),
        ("var c []byte; copy(&mut c, view(a))", "E102"),
        ("var c [2]int; copy(&mut c, a)", "E102"),
        ("copy(&mut a[0], b)", "E102"),
        ("copy(&mut a)", "E102"),
        ("copy(&mut a, b, b)", "E102"),
        ("other := a; copy(&mut a, b)", "E204"),
        ("other := b; copy(&mut a, b)", "E204"),
    ] {
        reject(body, code);
    }
}

#[test]
fn copy_preserves_bounds_and_returns_the_shorter_length() {
    for body in [
        "n := copy(&mut a, b); println(a[n])",
        "n := copy(&mut b, a[:]); println(a[n])",
        "copy(&mut a, b); a[2]++",
        "copy(&mut a, b); a[cap(a) - 5]++",
        "if true { copy(&mut a, b) }; a[2]++",
    ] {
        reject(body, "E104");
    }
    reject("var z []int; println(1 / copy(&mut a, z))", "E107");
    check(&source("n := copy(&mut b, a); println(b[n])")).unwrap();
}

#[test]
fn existing_declarations_shadow_copy() {
    check(&source("copy := 42; println(copy)")).unwrap();
    reject("copy := 42; copy(&mut a, b)", "E101");
    let ir = emit_llvm(
        "package main
func copy(x int) int { return x }
func main() { println(copy(42)) }",
    )
    .unwrap();
    assert!(ir.contains("call i64 @gown.copy("));
    assert!(!ir.contains("@buf.copy"));
}

#[test]
fn copy_uses_buffer_profiles_and_accepts_returned_views() {
    let s = r#"package main
import "bytes"
func main() {
    var buf bytes.Buffer
    buf.WriteString("abc")
    dst := make([]byte, 1)
    n := copy(&mut dst, buf.Bytes())
    buf.Reset()
    println(dst[n-1])
}"#;
    let ir = emit_llvm(s).unwrap();
    let main = ir.split_once("define i32 @main()").unwrap().1;
    assert_eq!(main.matches("call i64 @gown.internal.copyByte(").count(), 1);
    check(include_str!("../../../examples/copy.gown")).unwrap();
    let s = &source("copy(&mut a, b)");
    let mut opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(s, opts).unwrap();
    assert!(emit_llvm_with(s, opts)
        .unwrap()
        .contains("@gown.internal.copyInt"));
    opts.profile = Profile::Core;
    let err = check_with(s, opts).unwrap_err();
    assert_eq!(err.code, "E302");
    assert_eq!(
        emit_llvm_with(s, opts).unwrap_err().to_string(),
        err.to_string()
    );
}

fn dynamic(body: &str) -> String {
    format!(
        "package main
import list \"slices\"
func test(src &[]int, n int, flag bool) {{
    {body}
}}
func main() {{}}"
    )
}

#[test]
fn dynamic_count_matches_the_end_of_the_shorter_input() {
    for body in [
        "a := list.Clone(src); copied := copy(&mut a,src); println(a[copied])",
        "a := make([]int,len(src)); println(src[copy(&mut a,src[:])])",
        "a := make([]int,cap(src)); k := copy(&mut a,src); println(src[k])",
        "a := make([]int,len(src)+2); k := copy(&mut a,src); println(src[k])",
        "a := make([]int,len(src)-1); k := copy(&mut a,src); println(a[k])",
        "a := make([]int,n); b := make([]int,n); k := copy(&mut a,b); println(b[k])",
        "a := make([]int,n); b := make([]int,n+1); k := copy(&mut b,a); println(a[k])",
        "a := make([]int,n,6); b := make([]int,6); k := copy(&mut b,a); println(a[k])",
        "a := make([]int,n,len(src)); k := copy(&mut a,src); println(a[k])",
        "a := make([]int,n); b := make([]int,n+2); k := copy(&mut a,b); b = append(b,5); println(a[k])",
    ] {
        let s = dynamic(body);
        let error = check(&s).expect_err(body);
        assert_eq!(error.code, "E104", "{body}: {error}");
        assert_eq!(error.span.line, 4);
        assert!(!error.related.is_empty());
        assert_eq!(emit_llvm(&s).unwrap_err().to_string(), error.to_string());
    }
}

#[test]
fn dynamic_count_can_index_longer_grown_or_unrelated_storage() {
    for body in [
        "a := make([]int,n); k := copy(&mut a,src); println(src[k])",
        "a := make([]int,n); k := copy(&mut a,src); println(a[k])",
        "a := make([]int,len(src)+2); k := copy(&mut a,src); println(a[k])",
        "a := make([]int,len(src)-1); k := copy(&mut a,src); println(src[k])",
        "a := list.Clone(src); k := copy(&mut a,src); a = append(a,1); println(a[k])",
        "a := list.Clone(src); if flag { a = append(a,1) }; k := copy(&mut a,src); println(a[k])",
        "a := make([]int,n); n++; b := make([]int,n); k := copy(&mut b,a); println(b[k])",
        "a := make([]int,n); b := make([]int,n+1); k := copy(&mut a,b); println(a[k-1])",
        "a := list.Clone(src); k := copy(&mut a,src); a = make([]int,k+1); println(a[k])",
        "a := list.Clone(src); k := copy(&mut a,src); if flag { k-- }; println(a[k])",
    ] {
        check(&dynamic(body)).unwrap();
    }
}

#[test]
fn byte_copy_borrows_utf8_without_a_terminator_or_a_move() {
    let s = include_str!("../../../examples/copy-string.gown");
    let ir = emit_llvm(s).unwrap();
    // Only the caller's explicit Clone("xy") creates a second owner.
    // Separate the two application functions from the strings package.
    for (signature, clones) in [
        ("define i32 @main()", 1),
        ("define internal i64 @gown.write(", 0),
    ] {
        let body = ir
            .split_once(signature)
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(
            body.matches("call %buf @gown.strings.Clone(").count(),
            clones,
            "{body}"
        );
    }
    let literal = emit_llvm(&source(
        r#"dst := make([]byte,3); copy(&mut dst,"λ"); println(dst[2])"#,
    ))
    .unwrap();
    assert!(literal.contains("call i64 @gown.internal.copyByte("));
    let main = literal.split_once("define i32 @main()").unwrap().1;
    assert!(!main.contains("call %buf @string.own("));
    assert!(main.contains("ptr @.literal0.buf"));
    for body in [
        r#"dst := make([]byte,2); s := "hi"; copy(&mut dst,&s); println(s)"#,
        r#"dst := make([]byte,1); s := "hi"; r := &s; copy(&mut dst,r); println(len(r))"#,
        r#"dst := make([]byte,1); s := "hi"; p := &mut s; copy(&mut dst,p)"#,
        r#"dst := make([]byte,5); k := copy(&mut dst, "λ"); println(dst[k])"#,
    ] {
        check(&source(body)).unwrap();
    }
}

#[test]
fn invalid_string_copies_fail_before_emission() {
    for (body, code) in [
        (r#"copy(&mut a, "bad")"#, "E102"),
        (
            r#"dst := make([]byte,2); s := "hi"; copy(&mut s,dst)"#,
            "E102",
        ),
        (
            r#"dst := make([]byte,2); s := "hi"; copy(&mut dst,&mut s)"#,
            "E102",
        ),
        (
            r#"dst := make([]byte,2); s := "hi"; moved := s; copy(&mut dst,s)"#,
            "E204",
        ),
        (
            r#"dst := make([]byte,2); v := dst[:]; copy(&mut dst,"hi"); println(v[0])"#,
            "E201",
        ),
        (
            r#"dst := make([]byte,2); k := copy(&mut dst, "λ猫"); println(dst[k])"#,
            "E104",
        ),
        (
            r#"dst := make([]byte,8); s := "λ"; k := copy(&mut dst,s); println(s[k])"#,
            "E104",
        ),
        (
            r#"dst := make([]byte,8); k := copy(&mut dst,"猫"); println(dst[k+5])"#,
            "E104",
        ),
        (
            r#"dst := make([]byte,2); println(1/copy(&mut dst,""))"#,
            "E107",
        ),
    ] {
        reject(body, code);
    }
    for body in [
        r#"dst := make([]byte,n,4); k := copy(&mut dst,"λ猫"); println(dst[k])"#,
        r#"dst := make([]byte,len(s)); k := copy(&mut dst,s); println(dst[k])"#,
    ] {
        let s = format!("package main\nfunc test(s &string, n int) {{ {body} }}\nfunc main() {{}}");
        let err = check(&s).unwrap_err();
        assert_eq!(err.code, "E104");
        assert_eq!(emit_llvm(&s).unwrap_err().to_string(), err.to_string());
    }
}

#[test]
fn clone_uses_the_package_copy_even_if_main_shadows_it() {
    let program = include_str!("../../../tests/pass/clone-subranges.gown");
    let ir = emit_llvm(program).unwrap();
    assert!(ir.contains("call i64 @gown.copy("));
    for (package, kind) in [("slices", "Int"), ("bytes", "Byte")] {
        let symbol = format!("define internal %buf @gown.{package}.Clone(");
        let body = ir
            .split_once(&symbol)
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let call = format!("call i64 @gown.internal.copy{kind}(");
        assert_eq!(body.matches(&call).count(), 1, "{body}");
        assert!(!body.contains("call ptr @buf.at("), "{body}");
    }
    for (pkg, ty) in [("slices", "int"), ("bytes", "byte")] {
        for range in ["1:3", "1:1"] {
            let src = format!(
                r#"package main
import p "{pkg}"
func main() {{
    data := make([]{ty},4,9)
    part := p.Clone(data[{range}])
    println(part[cap(part)])
}}"#
            );
            let error = check(&src).unwrap_err();
            assert_eq!(error.code, "E104");
            assert_eq!(error.span.line, 6);
            assert_eq!(emit_llvm(&src).unwrap_err().to_string(), error.to_string());
        }
    }
}

#[test]
fn subrange_copy_kernel_borrows_distinct_owners() {
    let src = include_str!("../../../tests/bench/window.gown");
    let alloc = Options {
        profile: Profile::Alloc,
        library: true,
        ..Options::default()
    };
    let ir = emit_llvm_with(src, alloc).unwrap();
    let kernel = ir.split_once("define i64 @gown_kernel(").unwrap().1;
    assert_eq!(kernel.matches("call %buf @buf.make(").count(), 2);
    assert_eq!(
        kernel.matches("call i64 @gown.internal.copyInt(").count(),
        1
    );
    let conflict = src.replace("window(src, left", "window(dst, left");
    for (s, opts, code) in [
        (
            src,
            Options {
                profile: Profile::Core,
                ..alloc
            },
            "E302",
        ),
        (conflict.as_str(), alloc, "E201"),
    ] {
        let err = check_with(s, opts).unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err, emit_llvm_with(s, opts).unwrap_err());
    }
}

#[test]
fn complete_transfers_preserve_values_but_detach_storage() {
    for body in [
        r#"x := make([]byte,1); copy(&mut x, "λ"); println(1/(x[0]-206))"#,
        r#"x := make([]byte,2); s := "aλ"; copy(&mut x,s); println(1/(x[1]-206))"#,
        r#"x := make([]byte,2); s := "aλ"; copy(&mut x,s[1:]); println(1/(x[1]-187))"#,
        "x := make([]byte,1); y := []byte{1,255}; copy(&mut x, y[1:]); y[1]=3; println(1/(x[0]-255))",
        "x := []byte{1,2}; y := make([]byte,3); copy(&mut x,y); y[0]=1; println(1/x[0])",
        "x := []byte{1,2}; y := make([]byte,3); copy(&mut x[:],y); println(1/x[1])",
        "x := []byte{1,2}; p := &mut x; y := make([]byte,3); copy(p,y); println(1/x[1])",
        "x := []byte{1,2}; p := &mut x[1:]; y := make([]byte,3); copy(p,y); println(1/p[0])",
        "x := []byte{0,7}; var z []byte; copy(&mut x,z); println(1/x[0])",
        r#"x := []byte{0,7}; copy(&mut x[:1],""); println(1/x[0])"#,
        "x := []byte{0,7}; y := []byte{1}; copy(&mut x[:0],y); println(1/x[0])",
        "x := make([]int,3); copy(&mut b,x); println(1/b[2])",
        "x := make([]int,1); copy(&mut a,x); println(1/a[1])",
        "x := make([]int,3); copy(&mut b,view(x)); x[2]=5; println(1/b[2])",
        "var x []int; copy(&mut a,x); println(1/a[0])",
    ] {
        reject(body, "E107");
    }
    reject(
        r#"x := make([]byte,1); copy(&mut x,"λ"); println(a[x[0]])"#,
        "E104",
    );
}

#[test]
fn a_partial_write_does_not_replace_the_entire_owner() {
    for body in [
        r#"x := []byte{0,2}; copy(&mut x, "x"); println(1/x[0])"#,
        "x := []byte{1,2}; y := make([]byte,1); copy(&mut x,y); println(1/x[1])",
        "x := []byte{1,2}; y := make([]byte,1); copy(&mut x[1:],y); println(1/x[0])",
        "x := []byte{1,2}; y := make([]byte,2); copy(&mut x,y); x[0]=1; println(1/x[0])",
        "x := []byte{0,2}; y := []byte{3}; copy(&mut x[:1],y); println(1/x[0])",
        "x := []byte{0,2}; y := []byte{3}; p := &mut x[:]; copy(&mut p[:1],y); println(1/x[0])",
        r#"x := make([]byte,2); s := "λ"; copy(&mut x,s); v := x[1:]; println(v[0])"#,
        "copy(&mut b,a); println(1/b[2])",
        "copy(&mut a,b); println(1/a[0])",
    ] {
        emit_llvm(&source(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn dynamic_transfers_need_proof_of_coverage_or_an_unchanged_fill() {
    let program = |body: &str| {
        format!(
            "package main
import \"bytes\"
func run(n, m int) {{
    x := make([]byte, n)
    y := make([]byte, m)
    {body}
}}
func main() {{}}"
        )
    };
    for body in [
        "copy(&mut x,y); println(1/x[0])",
        "x[0]=7; z := make([]byte,n); copy(&mut x,z); println(1/x[0])",
        "x[0]=7; z := make([]byte,n+1); copy(&mut x[:],z); println(1/x[0])",
        "x[0]=7; z := make([]byte,len(x)); copy(&mut x,z); z[0]=9; println(1/x[0])",
        r#"z := make([]byte,n,2); copy(&mut z,"λ"); w := z[:1]; println(1/(w[0]-206))"#,
        "z := []byte{1,2}; copy(&mut z,x[:2]); w := bytes.Clone(z); z[0]=7; println(1/w[0])",
    ] {
        let src = program(body);
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, "E107", "{body}: {err}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
    for body in [
        "x[0]=7; copy(&mut x,y); println(1/x[0])",
        "x[0]=7; z := make([]byte,n-1); copy(&mut x,z); println(1/x[0])",
        "y[0]=7; copy(&mut x,y); println(1/x[0])",
        "x[0]=7; z := make([]byte,n); copy(&mut x[1:],z); println(1/x[0])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn partial_integer_transfers_preserve_known_prefixes_and_neighbors() {
    for body in [
        "copy(&mut b,a); println(1/b[1])",
        "copy(&mut b,a); println(1/(b[2]-5))",
        "copy(&mut b[1:],a); println(1/b[2])",
        "copy(&mut b[1:],a); println(1/(b[0]-3))",
        "copy(&mut b[1:2],a); println(1/(b[2]-5))",
        "copy(&mut b[1:2],a); println(1/b[1])",
        "copy(&mut a,b[1:2]); b[1]=9; println(1/(a[0]-4))",
        "copy(&mut a,b[1:2]); a=append(a,4); println(1/a[1])",
        "x:=[]int{1,2,3,4}; v:=&mut x[1:]; w:=&mut v[1:]; copy(w,b[2:]); println(1/(v[1]-5))",
        "x:=[]int{1,2,3,4}; v:=&mut x[1:]; w:=&mut v[1:]; copy(w,b[2:]); println(1/(x[2]-5))",
        "x:=[]int{1,2,3,4}; v:=&mut x[1:]; w:=&mut v[1:]; copy(w,b[2:]); println(1/(x[3]-4))",
        "x:=make([]int,1152921504606846975); y:=make([]int,1152921504606846974); x[3]=7; copy(&mut x,y); println(1/x[3])",
        "x:=make([]int,1152921504606846975); y:=make([]int,1152921504606846974); y[3]=7; copy(&mut x[1:],y); println(1/(x[4]-7))",
    ] {
        reject(body,"E107");
    }
    reject("copy(&mut a,b[1:2]); println(b[a[0]])", "E104");
    reject("b[1]=256; copy(&mut a,b[1:2]); c:=[]byte{a[0]}", "E105");
}

#[test]
fn unknown_prefixes_do_not_reuse_stale_entries_or_change_the_tail() {
    let program = |s: &str| {
        format!("package main\nfunc f(input &[]int,n int) {{ a:=[]int{{0,0,7}}; {s} }}\nfunc main() {{}}")
    };
    for body in [
        "copy(&mut a,input[:2]); println(1/a[1])",
        "a[1]=0; copy(&mut a[1:],input[:1]); println(1/a[1])",
        "copy(&mut a,input); println(1/a[0])",
        "x:=[]int{2}; copy(&mut a[n:],x); println(1/a[1])",
        "x:=[]int{2}; copy(&mut a,x); println(1/a[0])",
        "x:=[]int{n,2}; copy(&mut a,x); println(1/a[0])",
        "x:=[]int{2}; copy(&mut a[1:2],x); println(1/a[1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    for body in [
        "copy(&mut a,input[:2]); println(1/(a[2]-7))",
        "copy(&mut a[1:],input[:1]); println(1/a[0])",
        "x:=[]int{n,2}; copy(&mut a,x); println(1/(a[1]-2))",
        "x:=[]int{n,2}; copy(&mut a,x); println(1/(a[2]-7))",
    ] {
        let src = program(body);
        let d = check(&src).expect_err(body);
        assert_eq!(d.code, "E107", "{body}: {d}");
        assert_eq!(d, emit_llvm(&src).unwrap_err());
    }
}
