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
    assert_eq!(ir.matches("call i64 @gown.internal.copyByte(").count(), 1);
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
