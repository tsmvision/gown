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
fn a_nested_view_preserves_the_lending_field() {
    let good = include_str!("../../../tests/pass/field-view.gown");
    emit_llvm(good).unwrap();
    let bad = include_str!("../../../tests/fail/field-view-conflict.gown");
    let issue = check(bad).unwrap_err();
    assert_eq!((issue.code, issue.span.line), ("E201", 17));
    assert_eq!(issue.related[0].0.line, 16);
    assert_eq!(issue.related[1].0.line, 18);
    assert_eq!(emit_llvm(bad).unwrap_err(), issue);

    for action in [
        "frame = Frame{}",
        "frame.Left = []byte{0}",
        "owner := frame; println(owner.Count)",
    ] {
        let src = bad.replace("change(&mut frame.Left)", action);
        let error = check(&src).expect_err(action);
        assert_eq!((error.code, error.span.line), ("E201", 17), "{error}");
        assert_eq!(emit_llvm(&src).unwrap_err(), error);
    }
    for body in [
        "p := trim(a); q := p[1:]; a = append(a, 2); println(q[0])",
        "p := trim(a); q := p[1:]; a[0]++; println(q[1])",
    ] {
        reject(body, "E201");
    }
    emit_llvm(&program(
        "p := trim(a); q := p[1:]; println(q[0]); a = append(a, 2)",
    ))
    .unwrap();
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
    let bad = src.replace("a[len(part)]", "part[1]");
    let err = check_with_packages(&bad, options, &[pkg]).unwrap_err();
    assert_eq!(err.diagnostic.code, "E104");
    assert_eq!(
        err,
        emit_llvm_with_packages(&bad, options, &[pkg]).unwrap_err()
    );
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

fn forwarded(body: &str) -> String {
    format!(
        "package main
func first(a &[]int) &[]int {{ return pair(a) }}
func pair(a &[]int) &[]int {{ return a[1:3] }}
func tail(a &[]int) &[]int {{ return a[1:] }}
func right(a &[]int) &[]int {{ p := first(a); return p[1:] }}
func either(a &[]int, b bool) &[]int {{ if b {{ return a[2:4] }}; return a[:2] }}
func unknown(a &[]int, b bool) &[]int {{ if b {{ return a[1:] }}; return a[:2] }}
func test(a &[]int, flag bool) {{
    {body}
}}
func main() {{}}"
    )
}

#[test]
fn returned_extent_reaches_the_first_invalid_index() {
    for body in [
        "p := first(a); println(p[2])",
        "p := first(a); println(p[cap(p)])",
        "p := tail(a); println(p[len(a)-1])",
        "p := right(a); println(p[1])",
        "p := either(a,flag); println(p[2])",
        "v := make([]int,5,9); p := tail(v); println(p[4])",
        "v := make([]int,5,9); p := first(v); println(v[cap(p)-3])",
        "v := make([]int,5,9); p := right(v); println(v[cap(p)-2])",
        "v := make([]int,5,9); p := tail(tail(v)); println(p[3])",
        "p := first(a[1:]); q := p[1:]; println(q[1])",
        "v := make([]int,2,20); first(v)",
        "v := make([]int,4); x := v[:2]; pair(x)",
        "var empty []int; tail(empty)",
    ] {
        let src = forwarded(body);
        let err = check(&src).expect_err(body);
        assert_eq!(err.code, "E104", "{body}: {err}");
        assert_eq!(err.to_string(), emit_llvm(&src).unwrap_err().to_string());
    }
    let s = include_str!("../../../tests/fail/returned-bounds.gown");
    assert_eq!(check(s).unwrap_err().span.line, 14);
}

#[test]
fn returned_view_dimensions_are_independent_across_paths() {
    for body in [
        "p := unknown(a,flag); println(p[2])",
        "p := first(a); println(p[1])",
        "p := tail(a); println(a[len(p)])",
        "p := right(a); println(p[0])",
        "p := either(a,flag); println(p[1])",
        "v := make([]int,5,9); p := first(v); println(v[cap(p)-4])",
        "v := make([]int,5); p := tail(tail(v)); println(p[2])",
        "v := make([]int,5); p := either(v,flag); println(v[cap(p)])",
        "v := make([]int,5); p := tail(v); k := len(p); v = make([]int,8); println(v[k])",
    ] {
        check(&forwarded(body)).unwrap();
    }
    check(include_str!("../../../tests/pass/returned-bounds.gown")).unwrap();
}

#[test]
fn recursive_view_results_and_mutating_receivers_are_conservative() {
    check(
        "package main
func f(a &[]int, n int) &[]int { if n == 0 { return a[:] }; return g(a, n-1) }
func g(a &[]int, n int) &[]int { b := a[1:]; return f(b,n) }
func main() { a := []int{4,5}; v := f(a,1); println(a[len(v)]) }",
    )
    .unwrap();
    check(
        r#"package main
import "bytes"
func push(b &mut bytes.Buffer) &[]byte {
    b.WriteString("ok")
    v := b.Bytes()
    return v[1:2]
}
func main() { var b bytes.Buffer; v := push(&mut b); println(v[0]) }"#,
    )
    .unwrap();
}

fn end_relative(ty: &str, body: &str) -> String {
    let program = format!(
        "package main
func trim(a &[]{ty}) &[]{ty} {{ return a[1:len(a)-1] }}
func pair(a &[]{ty}) &[]{ty} {{ return a[len(a)-3:len(a)-1] }}
func last(a &[]{ty}) &[]{ty} {{ return a[len(a)-1:] }}
func inner(a &[]{ty}) &[]{ty} {{ return pair(trim(a)) }}
func final(a &[]{ty}) &[]{ty} {{ return last(pair(a)) }}
func alternate(a &[]{ty}, b bool) &[]{ty} {{ if b {{ return a[:2] }}; return pair(a) }}
func maybe(a &[]{ty}, b bool) &[]{ty} {{ if b {{ return a[:1] }}; return pair(a) }}
func suffix(a &[]{ty}, n int) &[]{ty} {{ return a[len(a)-n:] }}
func test(a &[]{ty}, flag bool, n int) {{
    v := make([]{ty}, 6, 9)
    {body}
}}
func main() {{}}"
    );
    program.replace("[]T", &format!("[]{ty}"))
}

#[test]
fn suffixes_propagate_end_offsets_and_input_requirements() {
    for ty in ["int", "byte"] {
        for body in [
            "p := pair(a); println(p[2])",
            "p := last(a); println(p[1])",
            "p := trim(a); println(p[len(a)-2])",
            "p := trim(trim(a)); println(p[len(a)-4])",
            "t := trim(a); p := trim(t); println(p[len(t)-2])",
            "p := alternate(a,flag); println(p[2])",
            "p := inner(a); println(p[2])",
            "p := final(a); println(p[1])",
            "p := pair(v); println(v[cap(p)])",
            "p := inner(v); println(v[cap(p)-1])",
            "p := final(v); println(p[cap(p)-4])",
            "short := make([]T,2,10); pair(short)",
            "var empty []T; last(empty)",
            "trim(v[:1])",
            "pair(v[3:5])",
        ] {
            let s = end_relative(ty, body);
            let err = check(&s).expect_err(body);
            assert_eq!(err.code, "E104", "{body}: {err}");
            assert_eq!(err.span.line, 12, "{body}: {err}");
            assert_eq!(err.to_string(), emit_llvm(&s).unwrap_err().to_string());
        }
    }
}

#[test]
fn different_return_paths_and_unknown_endpoints_keep_dynamic_checks() {
    for ty in ["int", "byte"] {
        for body in [
            "p := pair(a); println(p[1])",
            "p := trim(a); println(p[len(a)-3])",
            "p := trim(trim(a)); println(p[len(a)-5])",
            "t := trim(a); p := trim(t); println(p[len(t)-3])",
            "p := last(a); println(p[0])",
            "p := alternate(v,flag); println(v[cap(p)-4])",
            "p := maybe(a,flag); println(p[1])",
            "p := suffix(a,n); println(p[2])",
            "p := pair(v); println(v[cap(p)-1])",
            "p := inner(v); println(v[cap(p)-2])",
            "p := final(v); println(p[cap(p)-5])",
            "p := pair(v[2:5]); println(p[1])",
            "p := trim(v[:2]); println(len(p))",
        ] {
            let s = end_relative(ty, body);
            check(&s).unwrap_or_else(|e| panic!("{body}: {e}"));
        }
    }
}

#[test]
fn returned_views_require_enough_input_for_intermediate_steps() {
    for ty in ["int", "byte"] {
        for (body, required) in [
            ("inner(v[:4])", 5),
            ("final(v[:2])", 3),
            ("inner(v[2:])", 5),
            ("alternate(v[:1],flag)", 2),
        ] {
            let src = end_relative(ty, body);
            let err = check(&src).expect_err(body);
            assert_eq!(err.code, "E104");
            assert_eq!(err.span.line, 12);
            assert!(
                err.message
                    .contains(&format!("at least {required} elements")),
                "{err}"
            );
            assert_eq!(err.to_string(), emit_llvm(&src).unwrap_err().to_string());
        }
        for body in [
            "inner(v[:5])",
            "final(v[:3])",
            "alternate(v[:2],flag)",
            "maybe(v[:1],flag)",
            "suffix(v,n)",
        ] {
            check(&end_relative(ty, body)).unwrap_or_else(|e| panic!("{body}: {e}"));
        }
    }
}

#[test]
fn prefixes_empty_results_and_cycles_do_not_overstate_their_needs() {
    let base = r#"package main
func head(a &[]int) &[]int { return a[:4] }
func none(a &[]int) &[]int { v := head(a); return v[:0] }
func maybe(a &[]int, b bool) &[]int { if b { return none(a) }; return a[:2] }
func bounded(a &[]int, n int) &[]int { return a[n:3] }
func recurse(a &[]int, n int) &[]int { if n == 0 { return a[:] }; return recurse(a[1:], n-1) }
func main() { a := make([]int, 4, 10); TEST }"#;
    for (n, call) in [
        (4, "none(a[:3])"),
        (2, "maybe(a[:1],false)"),
        (3, "bounded(a[:2],1)"),
    ] {
        let src = base.replace("TEST", call);
        let err = check(&src).expect_err(call);
        assert_eq!(err.code, "E104");
        assert!(
            err.message.contains(&format!("at least {n} elements")),
            "{err}"
        );
        assert_eq!(err.to_string(), emit_llvm(&src).unwrap_err().to_string());
    }
    for call in [
        "none(a)",
        "maybe(a[:2],false)",
        "bounded(a[:3],3)",
        "recurse(a[:0],0)",
    ] {
        check(&base.replace("TEST", call)).unwrap();
    }
}

#[test]
fn shared_prefix_uses_the_original_integer_argument() {
    for ty in ["int", "byte"] {
        let source = |body: &str| {
            format!(
                "package main
func prefix(n int, a &[]{ty}) &[]{ty} {{ return a[:n] }}
func change(n &mut int) {{ *n++ }}
func bumped(a &[]{ty}, n int) &[]{ty} {{ n++; return a[:n] }}
func indirect(a &[]{ty}, n int) &[]{ty} {{ change(&mut n); return a[:n] }}
func choose(a &[]{ty}, n, m int, yes bool) &[]{ty} {{ if yes {{ return a[:n] }}; return a[:m] }}
func test(n int, a &[]{ty}) {{ {body} }}
func main() {{}}"
            )
        };
        for body in [
            "prefix(-1,a)",
            "prefix(len(a)+1,a)",
            "prefix(3,a[:2])",
            "k := 3; p := prefix(k,a); println(p[3])",
            "p := prefix(0,a); println(p[0])",
            "p := prefix(n,a); println(p[n])",
            "p := prefix(n+1,a); println(p[n+1])",
            "p := prefix(2,a); prefix(3,p)",
        ] {
            let s = source(body);
            let err = check(&s).expect_err(body);
            assert_eq!(err.code, "E104", "{body}: {err}");
            assert_eq!(err.span.line, 7, "{body}: {err}");
            assert_eq!(err.to_string(), emit_llvm(&s).unwrap_err().to_string());
        }
        for body in [
            "p := prefix(n,a); println(p[n-1])",
            "p := prefix(n,a); n--; println(p[n])",
            "p := prefix(2,a); println(p[1])",
            "p := prefix(2,a); println(a[len(p)])",
            "p := bumped(a,2); println(p[2])",
            "p := indirect(a,2); println(p[2])",
            "p := choose(a,2,3,false); println(p[2])",
        ] {
            check(&source(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
        }
    }
}

#[test]
fn imported_prefix_retains_the_bound_in_its_own_signature() {
    let pkg = Package {
        path: "demo/view",
        source: "package view\nfunc Head(a &[]byte, n int) &[]byte { return a[:n] }",
    };
    let s = "package main\nimport v \"demo/view\"\nfunc main() { a := make([]byte,3,9); p := v.Head(a,2); println(p[1]) }";
    let opts = Options::default();
    check_with_packages(s, opts, &[pkg]).unwrap();
    for bad in [s.replace("p[1]", "p[2]"), s.replace("a,2", "a,4")] {
        let e = check_with_packages(&bad, opts, &[pkg]).unwrap_err();
        assert_eq!(e.package, None);
        assert_eq!(e.diagnostic.code, "E104");
        assert_eq!(e, emit_llvm_with_packages(&bad, opts, &[pkg]).unwrap_err());
    }
}
