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

#[test]
fn scalar_endpoints_match_all_small_buffer_intervals() {
    let mut rejected = 0;
    let mut accepted = 0;
    for element in ["byte", "int"] {
        for scalar in ["int", "uint32"] {
            let definitions = format!(
                "package main
func cut(a &[]{element}, i, j {scalar}) &[]{element} {{ return a[i:j] }}
func relay(j {scalar}, a &[]{element}, i {scalar}) &[]{element} {{ return cut(a,i,j) }}
func tail(a &[]{element}, i {scalar}) &[]{element} {{ return a[i:] }}"
            );
            for n in 0_i64..=4 {
                let capacity = n + 7;
                let mut endpoints: Vec<i64> = (0..=n + 1).collect();
                endpoints.push(if scalar == "int" {
                    -1
                } else {
                    i64::from(u32::MAX)
                });
                for &lo in &endpoints {
                    for hi in endpoints.iter().copied().map(Some).chain([None]) {
                        let calls: &[&str] = if hi.is_some() {
                            &["cut(data, first, last)", "relay(last, data, first)"]
                        } else {
                            &["tail(data, first)"]
                        };
                        let high = hi.unwrap_or(n);
                        // Validate against the initialized length, independently of capacity.
                        let wrong = if !(0..=n).contains(&lo) {
                            Some(("first", "lower bound"))
                        } else if !(0..=n).contains(&high) {
                            Some(("last", "upper bound"))
                        } else if lo > high {
                            Some(("first", "exceeds"))
                        } else {
                            None
                        };
                        for call in calls {
                            let invocation = format!("    part := {call}");
                            let source = format!(
                                "{definitions}
func main() {{
    data := make([]{element},{n},{capacity})
    var first {scalar} = {lo}
    var last {scalar} = {high}
{invocation}
    println(len(part))
}}"
                            );
                            if let Some((marker, reason)) = wrong {
                                let error = check(&source).expect_err(&source);
                                assert_eq!(error.code, "E104", "{source}");
                                assert_eq!(error.span.line, 9, "{source}");
                                assert_eq!(
                                    error.span.column,
                                    invocation.find(marker).unwrap() + 1,
                                    "{source}"
                                );
                                assert!(error.message.contains(reason), "{source}: {error}");
                                assert_eq!(error, emit_llvm(&source).unwrap_err());
                                rejected += 1;
                            } else {
                                check(&source).unwrap_or_else(|e| panic!("{source}: {e}"));
                                let bad =
                                    source.replace("len(part)", &format!("part[{}]", high - lo));
                                let error = check(&bad).expect_err(&bad);
                                assert_eq!(
                                    (error.code, error.span.line, error.span.column),
                                    ("E104", 10, 13),
                                    "{bad}"
                                );
                                assert_eq!(error, emit_llvm(&bad).unwrap_err());
                                accepted += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!((accepted, rejected), (340, 840));
}

fn windows(kind: &str, body: &str) -> String {
    format!(
"package main
func window(a &[]{kind}, start, size int) &[]{kind} {{
    end := start + size
    return a[start:end]
}}
func direct(a &[]{kind}, start, size int) &[]{kind} {{ return a[start:size+start] }}
func forward(n int, a &[]{kind}, from int) &[]{kind} {{ return window(a, from, n) }}
func change(n &mut int) {{ *n++ }}
func longer(a &[]{kind}, i, n int) &[]{kind} {{ k := i + n; change(&mut k); return a[i:k] }}
func choice(a &[]{kind}, i, n int, f bool) &[]{kind} {{ if f {{ return a[i:i+n] }}; return a[i:] }}
func zeroed(a &[]{kind}, i, n int, f bool) &[]{kind} {{ var k int; if f {{ k=i+n }}; return a[i:k] }}
func test(src &[]{kind}, q int, flag bool) {{
    data := make([]{kind}, 4, 8)
    {body}
}}
func main() {{}}")
}

#[test]
fn counted_intervals_keep_start_separate_from_size() {
    for kind in ["byte", "int"] {
        for body in [
            "window(data, 2, 3)",
            "window(data, 0, -1)",
            "window(data, -1, 2)",
            "direct(data, 3, 2)",
            "forward(2, data, 3)",
            "window(src, 1, 9223372036854775807)",
            "window(src, len(src), 1)",
            "window(src, 1, len(src))",
            "window(src, 2, len(src)-1)",
            "window(src, q, -1)",
            "p := window(data, 1, 2); println(p[2])",
            "p := window(data, 1, 2); println(data[cap(p)-3])",
            "p := window(src, q, 3); println(p[3])",
            "p := window(src, 0, q); println(p[q])",
            "p := window(src, q, 0); println(p[0])",
            "p := direct(src, 1, q); println(p[q])",
            "p := forward(q, src, 1); println(p[q])",
            "p := window(src, 1, len(src)-1); println(p[len(src)-1])",
            "p := window(data, 1, 2); window(p, 1, 2)",
        ] {
            let s = windows(kind, body);
            let e = check(&s).expect_err(body);
            assert_eq!((e.code, e.span.line), ("E104", 14), "{body}: {e}");
            assert_eq!(e, emit_llvm(&s).unwrap_err());
        }
        for body in [
            "p := window(data, 4, 0); println(cap(p))",
            "p := window(data, 1, 2); println(data[cap(p)-4])",
            "p := forward(2,data,2); println(p[1])",
            "p := window(src, 1, len(src)-1); println(p[len(src)-2])",
            "p := direct(src, q, 2); println(p[1])",
            "p := longer(data, 1, 1); println(p[1])",
            "p := choice(data, 1, 2, flag); println(p[2])",
            "p := zeroed(data,0,2,false); println(len(p))",
            "p := window(src, 1, q); q--; println(p[q])",
        ] {
            check(&windows(kind, body)).unwrap_or_else(|e| panic!("{body}: {e}"));
        }
    }
    let bad = include_str!("../../../tests/fail/window-size.gown");
    let e = check(bad).unwrap_err();
    assert_eq!(
        (e.span.line, e.span.column, e.related[0].0.column),
        (10, 18, 15)
    );
    assert!(e.message.contains("size 3") && e.message.contains("0..=2"));
}

#[test]
fn interval_inference_ignores_modified_values_and_unrelated_additions() {
    for code in [
        "end := i + n; end++; return a[i:end]",
        "end := i + n; i--; return a[i:end]",
        "end := i + n + 1; return a[i:end]",
        "end := n + 2; return a[i:end]",
        "alias := i; alias++; return a[i:alias+n]",
    ] {
        let src = format!(
            "package main
func changed(a &[]int, i, n int) &[]int {{ {code} }}
func main() {{ a := []int{{1,2,3,4}}; p := changed(a,1,2); println(p[2]) }}"
        );
        check(&src).unwrap_or_else(|e| panic!("{code}: {e}"));
    }
}
