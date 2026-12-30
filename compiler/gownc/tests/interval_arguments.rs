use gownc::{check, check_with_packages, emit_llvm, emit_llvm_with_packages, Options, Package};

fn program(kind: &str, body: &str) -> String {
    format!("package main
func span(data &[]{kind}, lo, hi int) &[]{kind} {{ return data[lo:hi] }}
func shuffled(end int, data &[]{kind}, start int) &[]{kind} {{ return span(data,start,end) }}
func skip(data &[]{kind}, n int) &[]{kind} {{ return data[n:] }}
func words(a &[]{kind}, lo, hi uint32) &[]{kind} {{ return a[lo:hi] }}
func either(a &[]{kind}, lo, hi int, b bool) &[]{kind} {{ if b {{ return a[lo:hi] }}; return a[hi:] }}
func changed(a &[]{kind}, lo, hi int) &[]{kind} {{ lo--; return a[lo:hi] }}
func test(src &[]{kind}, n int, flag bool) {{
    data := make([]{kind},4,9)
    {body}
}}
func main() {{}}")
}

#[test]
fn calls_reject_invalid_arguments_at_the_scalar_expression() {
    for ty in ["byte", "int"] {
        for (body, marker, reason) in [
            ("span(data,-1,2)", "-1", "lower bound"),
            ("span(data,0,-1)", "-1", "upper bound"),
            ("span(data,3,1)", "3", "exceeds"),
            ("span(data,2,5)", "5", "upper bound"),
            ("k := 5; skip(data,k)", "k)", "lower bound"),
            ("skip(data, -1)", "-1", "lower bound"),
            ("shuffled(2,data,3)", "3", "exceeds"),
            ("shuffled(6,data,2)", "6", "upper bound"),
            ("words(data,0,4294967295)", "4294967295", "upper bound"),
            ("p := data[:2]; span(p,0,3)", "3", "upper bound"),
            ("span(src,n+1,n)", "n+1", "exceeds"),
        ] {
            let s = program(ty, body);
            let e = check(&s).expect_err(body);
            assert_eq!(e.code, "E104", "{e}");
            assert_eq!(e.span.line, 10, "{e}");
            assert_eq!(e.span.column, 5 + body.find(marker).unwrap(), "{body}: {e}");
            assert!(e.message.contains(reason), "{e}");
            assert_eq!(e.to_string(), emit_llvm(&s).unwrap_err().to_string());
        }
    }
    let e = check(include_str!("../../../tests/fail/interval-arguments.gown")).unwrap_err();
    assert_eq!(
        (e.span.line, e.span.column, e.related[0].0.column),
        (9, 13, 16)
    );
}

#[test]
fn returned_intervals_preserve_lengths_capacities_and_loans() {
    for ty in ["byte", "int"] {
        for body in [
            "p := span(data,1,3); println(p[2])",
            "p := span(data,1,3); println(data[cap(p)-4])",
            "p := span(src,n,n+3); println(p[3])",
            "p := shuffled(n+3,src,n); println(p[3])",
            "p := skip(data,2); println(p[2])",
            "p := skip(src,2); println(p[len(src)-2])",
            "p := skip(src,len(src)-2); println(p[2])",
            "p := skip(data,4); println(p[0])",
            "p := words(data,1,3); println(p[2])",
            "v := data[1:]; p := span(v,1,3); println(p[2])",
            "v := span(data,1,3); p := skip(v,1); println(p[1])",
        ] {
            let s = program(ty, body);
            let e = check(&s).expect_err(body);
            assert_eq!(e.code, "E104", "{e}");
            assert_eq!(e.span.line, 10);
            assert_eq!(e.to_string(), emit_llvm(&s).unwrap_err().to_string());
        }
        for body in [
            "p := span(data,1,3); println(p[1]); data[0]++",
            "p := span(data,1,3); println(data[cap(p)-5])",
            "p := span(src,n,n+3); println(p[2])",
            "p := skip(src,2); println(p[len(src)-3])",
            "p := skip(src,len(src)-2); println(p[1])",
            "p := changed(data,1,3); println(p[2])",
            "p := either(data,1,2,flag); println(p[1])",
            "p := words(data,1,3); println(p[1])",
            "p := span(data,4,4); println(len(p))",
            "p := shuffled(4,data,0); println(p[3])",
        ] {
            check(&program(ty, body)).unwrap_or_else(|e| panic!("{body}: {e}"));
        }
        let s = program(ty, "p := span(data,0,1); data[3]++; println(p[0])");
        let e = check(&s).unwrap_err();
        assert_eq!(e.code, "E201");
        assert_eq!(e.to_string(), emit_llvm(&s).unwrap_err().to_string());
    }
}

#[test]
fn forwarding_remaps_argument_indices_across_aliased_packages() {
    let view = Package {
        path: "demo/view",
        source: "package view\nfunc Part(a &[]byte, lo, hi int) &[]byte { return a[lo:hi] }",
    };
    let adapter = Package {
        path: "demo/relay",
        source: r#"package relay
import w "demo/view"
func Cut(high int, src &[]byte, low int) &[]byte { return w.Part(src,low,high) }
func Left(src &[]byte, high int) &[]byte { return w.Part(src,0,high) }
func Shift(src &[]byte, high int) &[]byte { return w.Part(src,0,high+1) }"#,
    };
    let s = r#"package main
import r "demo/relay"
func main() { data := make([]byte,4,8); p := r.Cut(3,data,1); println(p[1]) }"#;
    let opts = Options::default();
    for packages in [[view, adapter], [adapter, view]] {
        check_with_packages(s, opts, &packages).unwrap();
        check_with_packages(
            &s.replace("r.Cut(3,data,1)", "r.Shift(data,1)"),
            opts,
            &packages,
        )
        .unwrap();
        for bad in [
            s.replace("p[1]", "p[2]"),
            s.replace("3,data,1", "1,data,2"),
            s.replace("3,data,1", "5,data,2"),
            s.replace("r.Cut(3,data,1)", "r.Left(data,1)"),
        ] {
            let e = check_with_packages(&bad, opts, &packages).unwrap_err();
            assert_eq!(e.package, None);
            assert_eq!(e.diagnostic.code, "E104");
            assert_eq!(
                e,
                emit_llvm_with_packages(&bad, opts, &packages).unwrap_err()
            );
        }
    }
}
