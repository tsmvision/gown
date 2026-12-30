use gownc::{check, check_with_packages, emit_llvm, emit_llvm_with_packages, Options, Package};

fn program(body: &str) -> String {
    format!(
        "package main
func consume(x []int) {{}}
func see(x &[]int) int {{ return len(x) }}
func trim(x &[]int) &[]int {{ return x[1:] }}
func both(x &mut int, y &int) {{}}
func main() {{
    a := make([]int, 4, 9)
    {body}
}}"
    )
}

fn reject(body: &str, code: &str) {
    let s = program(body);
    let e = check(&s).expect_err(body);
    assert_eq!(e.code, code, "{body}: {e}");
    assert_eq!(e.span.line, 8);
    assert_eq!(emit_llvm(&s).unwrap_err().to_string(), e.to_string());
}

#[test]
fn subranges_have_their_own_bounds_and_one_owner() {
    check(include_str!("../../../examples/subranges.gown")).unwrap();
    for body in [
        "x := a[1:4]; y := x[:1]; println(y[0]); consume(a)",
        "x := a[4:]; println(len(x)); a[0]++",
        "n := see(a[2:3]); println(n); a = append(a, 1)",
        "p := &mut a; x := p[2:]; println(x[1]); p[0]++",
        "a[len(a[1:])]++",
        "var z []byte; v := z[0:0]; println(cap(v))",
        "var n uint32 = 1; v := a[n:uint32(4)]; println(v[2])",
        "x := a[1:3]; y := a[2:4]; println(x[0]+y[1])",
        "v := trim(a); println(a[len(v)])",
        "v := a[:1]; println(a[len(v)]); println(v[0])",
    ] {
        check(&program(body)).unwrap();
    }
    for body in [
        "v := a[1:]; a[0]++; println(v[0])",
        "v := a[1:2]; consume(a); println(len(v))",
        "v := a[1:]; w := v[:2]; a = append(a, 0); println(w[0])",
        "v := trim(a); a[1]++; println(v[0])",
        "v := a[1:]; both(&mut a[1], &v[0])",
        "copy(&mut a, a[1:2])",
        "for i := range a[1:] { a[i]++ }",
    ] {
        reject(body, "E201");
    }
    reject("consume(a); v := a[:2]", "E204");
    reject("v := a[1:4]; v[0]++", "E202");
    reject("consume(a[:2])", "E205");
    let s = "package main\nfunc bad() &[]int { a := []int{1}; return a[:1] }\nfunc main() {}";
    assert_eq!(check(s).unwrap_err().code, "E205");
    assert_eq!(emit_llvm(s).unwrap_err().code, "E205");
}

#[test]
fn both_limits_and_the_projected_length_are_checked_before_emission() {
    for body in [
        "x := a[-1:2]",
        "x := a[:-1]",
        "x := a[3:2]",
        "x := a[5:]",
        "x := a[:5]",
        "x := a[:cap(a)]",
        "x := a[1:3]; println(x[2])",
        "x := a[1:3]; y := x[:]; println(y[2])",
        "x := a[2:2]; println(x[0])",
        "x := a[1:3]; y := x[0:3]",
        "x := a[1:3]; println(a[cap(x)-4])",
        "x := a[1:]; y := x[1:]; println(y[2])",
        "x := a[:2]; k := len(x); println(x[k])",
        "lo := 3; hi := 2; x := a[lo:hi]",
        "v := a[1:3]; w := a[1:3]; k := len(w); println(v[k])",
        "b := make([]int,4); k := copy(&mut b, a[1:]); println(a[k+1])",
    ] {
        reject(body, "E104");
    }
    for body in ["x := a[false:]", "x := a[:true]", "x := 1; y := x[:2]"] {
        reject(body, "E102");
    }
    for body in ["x := a[::]", "x := a[1:2:3]", "x := a[1:2"] {
        reject(body, "E002");
    }
    let e = check(include_str!("../../../tests/fail/slice-bounds.gown")).unwrap_err();
    assert_eq!((e.span.line, e.span.column), (6, 16));
    assert!(e.message.contains("upper bound 3"));
}

#[test]
fn unknown_bounds_can_still_prove_a_failure() {
    for body in [
        "v := a[:len(a)+1]",
        "v := a[len(a)+1:]",
        "v := a[n+1:n]",
        "v := a[n:n]; println(v[0])",
        "v := a[:n]; println(v[n])",
        "v := a[:len(a)]; println(v[len(a)])",
        "v := a[n:]; println(v[len(v)])",
    ] {
        let s = format!("package main\nfunc test(a &[]int,n int) {{ {body} }}\nfunc main() {{}}");
        let e = check(&s).expect_err(body);
        assert_eq!(e.code, "E104", "{body}: {e}");
        assert_eq!(emit_llvm(&s).unwrap_err().to_string(), e.to_string());
    }
}

#[test]
fn imported_forwarders_keep_distinct_extents_and_shared_origins() {
    let pkg = Package {
        path: "demo/regions",
        source: "package regions
func First(a &[]int) &[]int { return clip(a) }
func clip(a &[]int) &[]int { return a[:1] }",
    };
    let src = "package main
import r \"demo/regions\"
func first(a &[]int) &[]int { return r.First(a) }
func main() { a := []int{1,2}; part := first(a); println(a[len(part)]) }";
    let options = Options::default();
    check_with_packages(src, options, &[pkg]).unwrap();
    let s = src.replace("println(a", "a[1]++; println(a");
    let err = check_with_packages(&s, options, &[pkg]).unwrap_err();
    assert_eq!(err.diagnostic.code, "E201");
    assert_eq!(
        err,
        emit_llvm_with_packages(&s, options, &[pkg]).unwrap_err()
    );
}

fn dynamic(body: &str) -> String {
    format!("package main\nfunc test(data &[]int, n int, flag bool) {{ {body} }}\nfunc main() {{}}")
}

#[test]
fn slice_lengths_cancel_matching_bases_and_retain_offsets() {
    for body in [
        "v := data[n:n+3]; println(v[3])",
        "v := data[n+1:4+n]; println(v[3])",
        "v := data[len(data)-3:len(data)-1]; println(v[2])",
        "v := data[len(data)-3:]; println(v[3])",
        "v := data[1:]; println(v[len(data)-1])",
        "v := data[1:]; println(v[cap(data)-1])",
        "v := data[1:n]; println(v[n-1])",
        "v := data[2:n+1]; println(v[n])",
        "v := data[1:len(data)-2]; println(v[len(data)-3])",
        "v := data[n:n+3]; w := v[:]; n++; println(w[3])",
        "v := data[1:]; end := len(data)-1; if flag { println(end) }; println(v[end])",
        "v := data[n:n+2]; w := v[1:]; println(w[1])",
        "v := data[n:n+2]; w := v[:3]",
    ] {
        let s = dynamic(body);
        let e = check(&s).expect_err(body);
        assert_eq!(e.code, "E104", "{body}: {e}");
        assert_eq!(emit_llvm(&s).unwrap_err().to_string(), e.to_string());
    }
    let e = check(include_str!("../../../tests/fail/slice-offset.gown")).unwrap_err();
    assert_eq!((e.span.line, e.related[0].0.line), (6, 5));
    assert!(e.message.contains("slice"));
}

#[test]
fn slice_offsets_do_not_reject_valid_last_elements_or_changed_bases() {
    for body in [
        "v := data[n:n+3]; println(v[2])",
        "v := data[len(data)-3:]; println(v[2])",
        "v := data[1:]; println(v[len(data)-2])",
        "v := data[1:n]; println(v[n-2])",
        "v := data[1:n]; n--; println(v[n-1])",
        "v := data[2:n+1]; if flag { n = 1 }; println(v[n-1])",
        "v := data[1:]; println(data[len(v)])",
        "v := data[:n]; w := data[1:n]; println(v[len(w)])",
        "other := make([]int,n); v := data[1:]; println(v[len(other)-1])",
    ] {
        check(&dynamic(body)).unwrap();
    }
}
