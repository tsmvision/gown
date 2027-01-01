use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        r#"package main
import (raw "bytes"; text "strings")
func change(p &mut []byte) {{ p[0] = 4 }}
func run(n int, dynamic &string, other &[]byte) {{
    data := []byte{{0,255,0,255,0}}
    pat := []byte{{0,255,0}}
    s := "λxλxλ"
    {body}
}}
func main() {{}}"#
    )
}

fn reject(src: &str, code: &str) {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

#[test]
fn transformed_lengths_are_checked_before_allocation_and_indexing() {
    let wrap = include_str!("../../../tests/fail/repeat-overflow.gown");
    reject(wrap, "E105");
    let d = check(wrap).unwrap_err();
    assert_eq!(d.span.line, 6);
    assert!(d.message.contains("18446744073709551616"));
    for body in [
        r#"t := text.Repeat("λ", -1)"#,
        "p := raw.Repeat(data, -1)",
        "p := raw.Repeat(data[:1], 1152921504606846976)",
        "p := raw.Repeat(data, 9223372036854775807)",
        "large := make([]byte, 1152921504606846975); p := raw.Replace(data, data[:1], large, 1)",
    ] {
        reject(&program(body), "E105");
    }
    for (body, end) in [
        (r#"t := text.Repeat("λ", 2)"#, 4),
        ("t := raw.Repeat(pat[1:], 3)", 6),
        (r#"t := text.Replace("aaaaa","aa","x",-1)"#, 3),
        (r#"t := text.Replace("λ猫","","!",2)"#, 7),
        ("t := raw.Replace(data,pat,data[:1],-1)", 3),
        ("t := raw.Replace(data,pat,other,0)", 5),
    ] {
        reject(&program(&format!("{body}; println(t[{end}])")), "E104");
        check(&program(&format!("{body}; println(t[{}])", end - 1))).unwrap();
    }
    reject(&program("p := raw.Repeat(other,0); println(p[0])"), "E104");
    reject(
        &program("m := data; p := raw.Replace(data,pat,m,1)"),
        "E204",
    );
    check(&program("p := raw.Repeat(data, n); println(len(p))")).unwrap();
    check(&program(
        r#"t := text.Replace(dynamic,"a","xyz",n); println(len(t))"#,
    ))
    .unwrap();
}

#[test]
fn results_are_byte_offsets_in_the_current_view() {
    for (expr, expected) in [
        ("text.Index(s, \"λxλ\")", 0),
        ("text.LastIndex(s, \"λxλ\")", 3),
        ("text.Index(s[2:], s[:3])", 1),
        ("text.LastIndex(\"λxλxλ\", s[3:])", 3),
        ("text.LastIndex(s, \"\")", 8),
        ("text.Index(\"\", \"\")", 0),
        ("text.Index(s, s[2:5])", 2),
        ("text.Index(s[2:],s)", -1),
        ("text.Index(text.TrimSpace(\"  λλ  \"), \"x\")", -1),
        ("raw.Index(data,pat)", 0),
        ("raw.LastIndex(data,pat)", 2),
        ("raw.Index(data[1:], pat)", 1),
        ("raw.LastIndex(data[1:4],pat[1:])", 0),
        ("raw.Index(data,pat[:0])", 0),
        ("raw.LastIndex(data[1:],pat[:0])", 4),
        ("raw.LastIndex(pat,data)", -1),
        ("raw.Index(pat,pat[1:])", 1),
        ("raw.Index(data[:0],pat)", -1),
    ] {
        let src = program(&format!("println(1 / ({expr} - ({expected})))"));
        reject(&src, "E107");
        check(&program(&format!(
            "println(1 / ({expr} - ({expected}) + 1))"
        )))
        .unwrap();
    }
}

#[test]
fn stable_results_survive_changes_and_new_searches_see_updated_inputs() {
    for body in [
        "pos := text.Index(s,\"q\"); s = \"q\"; println(s[pos])",
        "pos := raw.Index(pat,data); change(&mut data); println(data[pos])",
        "saved := raw.Clone(data); data[0]=4; println(pat[raw.LastIndex(saved,pat)+1])",
        "saved := text.Clone(s); s = \"\"; println(saved[text.LastIndex(saved,\"\")])",
        "moved := pat; println(data[raw.Index(moved,data)])",
        "s = \"λ\"; println(s[text.Index(s,\"x\")])",
    ] {
        reject(&program(body), "E104");
    }
    for body in [
        "println(s[text.Index(s,dynamic)])",
        "println(pat[raw.Index(other,pat)])",
        "println(data[raw.LastIndex(data[n:],pat)])",
        "pat[0] = 4; println(1/raw.Index(data,pat))",
        "change(&mut data); println(1/raw.Index(data,pat))",
        "if n == 0 { data[2]=4 }; println(1/raw.Index(data,pat))",
        "println(s[text.LastIndex(s,\"λxλ\")])",
        "println(data[raw.LastIndex(data,pat)])",
        "println(s[:text.LastIndex(s,\"\")])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    check("package main\nfunc Index(a,b &string) int {return 1}\nfunc main() {println(1/Index(\"a\",\"a\"))}").unwrap();
}

#[test]
fn counted_matches_and_comparison_signs_feed_scalar_checks() {
    for (expr, expected) in [
        ("text.Count(s, \"λxλ\")", 1),
        ("text.Count(\"aaaaa\", \"aa\")", 2),
        ("text.Count(s[2:], \"λ\")", 2),
        ("text.Count(s, \"\")", 6),
        ("text.Count(\"\", \"\")", 1),
        ("text.Count(s, \"X\")", 0),
        ("text.Compare(s, s[:2])", 1),
        ("text.Compare(s[:2], s[3:5])", 0),
        ("text.Compare(\"A\", \"λ\")", -1),
        ("raw.Count(data,pat)", 1),
        ("raw.Count(data,pat[:2])", 2),
        ("raw.Count(data,pat[:0])", 6),
        ("raw.Count(pat,data)", 0),
        ("raw.Compare(data,pat)", 1),
        ("raw.Compare(data[1:],pat)", 1),
        ("raw.Compare(pat,data[2:])", 0),
        ("raw.Compare(pat,data)", -1),
    ] {
        reject(
            &program(&format!("println(1 / ({expr} - ({expected})))")),
            "E107",
        );
        check(&program(&format!(
            "println(1 / ({expr} - ({expected}) + 1))"
        )))
        .unwrap();
    }
    for (body, code) in [
        (
            "p := []byte{237,160,128,247,191,191,191,255}; println(1/(raw.Count(p,pat[:0])-9))",
            "E107",
        ),
        (
            "p := []byte{237,160,128,247,191,191,191,255}; println(1/(raw.Count(p[1:],pat[:0])-8))",
            "E107",
        ),
        (
            "p := []byte{240,144,128,65,206,187}; println(p[raw.Count(p,pat[:0])])",
            "E104",
        ),
        (
            "p := []byte{240,144,128,65,206,187}; println(1/(raw.Count(p[1:],pat[:0])-5))",
            "E107",
        ),
        (
            "v := raw.Clone(pat); pat[0]=4; println(1/raw.Compare(v,data[2:]))",
            "E107",
        ),
        ("data[0] = raw.Compare(pat,data)", "E105"),
        ("s = \"\"; println(1/text.Count(s, \"x\"))", "E107"),
        ("sign := text.Compare(\"A\",s); println(s[sign])", "E104"),
    ] {
        reject(&program(body), code);
    }
    for body in [
        "change(&mut data); println(1/raw.Compare(data[:3],pat))",
        "if n == 0 { pat[1]=123 }; println(1/(raw.Count(data,pat)-1))",
        "println(data[raw.Count(data,other)])",
        "println(s[text.Compare(dynamic,s)])",
        "println(data[raw.Compare(data,pat)])",
        "println(s[text.Count(s,\"λ\")])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn empty_and_oversized_patterns_only_need_dimensions() {
    for (body, code) in [
        ("println(1/text.Index(dynamic,\"\"))", "E107"),
        (
            "var empty []byte; println(1/raw.Index(other,empty))",
            "E107",
        ),
        ("println(dynamic[text.LastIndex(dynamic,\"\")])", "E104"),
        (
            "v := other[1:]; end := raw.LastIndex(v,other[:0]); println(v[end])",
            "E104",
        ),
        (
            "v := raw.Clone(other); end := raw.LastIndex(other,v[:0]); println(v[end])",
            "E104",
        ),
        (
            "v := raw.Clone(other); end := raw.LastIndex(v,other[:0]); v[0]=45; println(v[end])",
            "E104",
        ),
        (
            "v := make([]byte,n,2); println(v[raw.Index(v,pat)])",
            "E104",
        ),
        ("v := make([]byte,2); println(1/raw.Count(v,pat))", "E107"),
        (
            "v := make([]byte,len(other)+1); println(data[raw.LastIndex(other,v)])",
            "E104",
        ),
        (
            "v := make([]byte,cap(other)+1); println(1/raw.Count(other,v))",
            "E107",
        ),
        ("println(1/text.Count(dynamic[1:],dynamic))", "E107"),
        (
            "tail := other[1:]; println(1/raw.Count(tail[1:],other))",
            "E107",
        ),
        (
            "q := make([]byte,1); println(1/(raw.Compare(q,q[:0])-1))",
            "E107",
        ),
        (
            "q := make([]byte,1); println(1/(raw.Compare(q[:0],q)+1))",
            "E107",
        ),
    ] {
        reject(&program(body), code);
    }
    for body in [
        "end := text.LastIndex(dynamic,\"\"); println(dynamic[:end])",
        "end := text.LastIndex(dynamic,\"\"); println(s[end])",
        "x := text.Clone(dynamic); end := text.LastIndex(x,\"\"); x = \"hello\"; println(x[end])",
        "x := raw.Clone(other); end := raw.LastIndex(x,x[:0]); x=append(x,11); println(x[end])",
        "x := raw.Clone(other); end := raw.LastIndex(x,x[:0]); change(&mut x); println(x[end])",
        "x := raw.Clone(other); end := raw.LastIndex(other,x[:0]); x=append(x,11); println(x[end])",
        "v := make([]byte,n,3); v[1]=255; println(v[raw.Index(v,pat)])",
        "v := make([]byte,3); v[1]=255; println(1/raw.Count(v,pat))",
        "v := make([]byte,len(other)); println(data[raw.LastIndex(other,v)])",
        "println(other[raw.Index(other,other[1:])])",
        "println(other[raw.LastIndex(other,other[n:])])",
        "println(1/text.Compare(dynamic[:2],s[:2]))",
        "v := make([]byte,2); v[0]=n; v[1]=128; println(1/(raw.Count(v,v[:0])-3))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn searching_the_same_descriptor_preserves_identity_without_conflating_views() {
    for body in [
        "println(1/raw.Index(other,other))",
        "println(1/text.LastIndex(dynamic,dynamic))",
        "println(1/(text.Count(dynamic,dynamic)-1))",
        "println(1/raw.Compare(other,other))",
        "v := other[n:]; println(1/(raw.Count(v,v)-1))",
        "v := dynamic[n:]; println(1/text.Compare(v,v))",
        "x := raw.Clone(other); v := &x; println(1/raw.LastIndex(v,x))",
        "x := text.Clone(dynamic); v := &x; println(1/text.Index(x,v))",
    ] {
        reject(&program(body), "E107");
    }
    reject(
        &program("v := other[n:]; println(data[raw.Index(v,v)-1])"),
        "E104",
    );
    for body in [
        "v := other[:1]; w := other[1:2]; println(1/raw.Compare(v,w))",
        "v := dynamic[:1]; w := dynamic[1:2]; println(1/text.Index(v,w))",
        "x := raw.Clone(other); x[0]=3; println(1/raw.Compare(x,other))",
        "println(1/text.LastIndex(dynamic,dynamic[n:]))",
        "x := raw.Clone(other); y := raw.Clone(other); y[0]=4; println(1/raw.Index(x,y))",
        "println(data[raw.LastIndex(other,other)])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }

    let fields = r#"package main
import "strings"
type Pair struct { A string; B string }
func test(p &Pair) { println(1/strings.Compare(p.A,p.B)) }
func main() {}"#;
    emit_llvm(fields).unwrap();
    reject(&fields.replace("p.B", "p.A"), "E107");
}

#[test]
fn full_views_match_the_original_only_along_actual_loans() {
    for body in [
        "println(1/raw.Compare(other[:],other))",
        "println(1/raw.Index(other[0:len(other)],other))",
        "v := dynamic[:]; w := v[:]; println(1/text.LastIndex(w,dynamic))",
        "v := other[n:]; println(1/(raw.Count(v[:],v)-1))",
        "x := raw.Clone(other); println(1/raw.Index(x[0:],x[:len(x)]))",
        "x := make([]byte,3); x[0] = n; println(1/raw.Compare(x[0:3],x))",
        "end := text.LastIndex(dynamic,\"\"); println(1/text.Compare(dynamic[:end],dynamic))",
    ] {
        reject(&program(body), "E107");
    }
    for body in [
        "x := raw.Clone(other); x[0]=3; println(1/raw.Compare(x[:],other[:]))",
        "v := make([]byte,len(other)); println(1/raw.Index(other[:],v[:]))",
        "v := other[:2]; w := other[1:3]; println(1/raw.Compare(v[:],w[:]))",
        "x := text.Clone(dynamic); x = \"xy\"; println(1/text.Compare(x[:],dynamic[:]))",
        "println(1/text.Compare(dynamic[n:],dynamic[:]))",
        "println(1/raw.LastIndex(other[:],other[:n]))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    let src = r#"package main
import "strings"
func full(s &string) &string { return s[0:len(s)] }
func pass(s &string) &string { return full(s) }
func test(s &string) { v := pass(s[:]); println(1/strings.Compare(s,v)) }
func main() {}"#;
    reject(src, "E107");
    emit_llvm(&src.replace("s[0:len(s)]", "s[1:len(s)]")).unwrap();
}

#[test]
fn compare_offsets_from_a_shared_ancestor_even_without_known_bytes() {
    for body in [
        "a := other[1:5]; b := a[1:3]; println(1/raw.Compare(b,other[2:4]))",
        "a := other[1:5]; b := other[2:]; println(1/raw.Index(a[1:3],b[:2]))",
        "a := dynamic[1:5]; b := a[1:3]; println(1/text.LastIndex(b,dynamic[2:4]))",
        "a := dynamic[n:]; b := a[1:5]; println(1/(text.Count(b[1:3],a[2:4])-1))",
        "a := other[1:]; b := a[:]; println(1/raw.Compare(b[1:3],other[2:4]))",
        "a := other[:4]; println(1/raw.Index(a,other[0:4]))",
        "lo := 1; if n == 0 { lo=1 }; a := other[lo:5]; println(1/raw.Compare(a[1:3],other[2:4]))",
    ] {
        reject(&program(body), "E107");
    }
    for body in [
        "a := other[1:5]; println(1/raw.Compare(a[1:3],other[1:3]))",
        "a := other[1:5]; println(1/raw.Compare(a[1:3],other[2:5]))",
        "a := dynamic[n:]; println(1/text.Compare(a[1:3],dynamic[2:4]))",
        "a := raw.Clone(other); a[2]=3; println(1/raw.Compare(a[2:4],other[2:4]))",
        "lo := 1; if n == 0 { lo=2 }; a := other[lo:5]; println(1/raw.Compare(a[1:3],other[2:4]))",
        "a := other[n:n+2]; println(1/raw.Compare(a,other[1:3]))",
        "a := dynamic[1:]; b := dynamic[2:]; println(1/text.Compare(a[:2],b[:2]))",
        "for i := 0; i < n; i++ { a := other[i:i+2]; println(1/raw.Compare(a,other[:2])) }",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }

    let calls = r#"package main
import "bytes"
func window(b &[]byte,start,size int) &[]byte { return b[start:start+size] }
func prefix(b &[]byte) &[]byte { return b[1:5] }
func test(b &[]byte) { v := prefix(b); w := window(v,1,2); println(1/bytes.Compare(w,b[2:4])) }
func main() {}"#;
    reject(calls, "E107");
    emit_llvm(&calls.replace("window(v,1,2)", "window(v,2,2)")).unwrap();
}

#[test]
fn explain_saved_offsets_counts_and_zero_divisors_at_the_original_call() {
    for (body, code, note) in [
        (
            "pos := raw.IndexByte(data,42)\nprintln(data[pos])",
            "E104",
            "bytes.IndexByte returns -1 because the search found no match",
        ),
        (
            "pos := text.LastIndex(s,\"\")\ncopy := pos\ns = \"xy\"\nprintln(s[copy])",
            "E104",
            "strings.LastIndex returns 8",
        ),
        (
            "pos := text.LastIndexByte(s, 7)\nvar a [2]int\nprintln(a[pos])",
            "E104",
            "strings.LastIndexByte returns -1",
        ),
        (
            "pos := raw.Compare(pat,data)\nprintln(s[pos])",
            "E104",
            "bytes.Compare returns -1",
        ),
        (
            "pos := text.Compare(s,s)\nprintln(1%pos)",
            "E107",
            "strings.Compare returns 0 because the inputs compare equal",
        ),
        (
            "pos := raw.Count(pat,data)\nprintln(1/pos)",
            "E107",
            "bytes.Count returns 0",
        ),
        (
            "pos := raw.Index(data,pat)\nif n==0 { data[0]=1 }\nprintln(1/pos)",
            "E107",
            "bytes.Index returns 0",
        ),
    ] {
        let src = program(body);
        let d = check(&src).unwrap_err();
        assert_eq!(d, emit_llvm(&src).unwrap_err());
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(d.span.line, 7 + body.lines().count(), "{body}");
        assert_eq!(d.related.len(), 1, "{body}: {d:?}");
        let (at, cause) = &d.related[0];
        assert_eq!((at.line, at.column), (8, 12), "{body}");
        assert!(cause.contains(note), "{cause}");
        if body.contains("Compare(pat") {
            assert!(!cause.contains("no match"));
        }
    }
    let d = check(include_str!("../../../tests/fail/search-nested.gown")).unwrap_err();
    assert!(d.message.contains("inputs compare equal"));
    assert!(d.related.is_empty());
}

#[test]
fn different_origins_keep_only_a_common_value_and_never_a_wrong_note() {
    for change in ["pos = -1", "pos = raw.LastIndexByte(data,17)"] {
        let src = program(&format!(
            "pos := raw.IndexByte(data,42); if n==0 {{ {change} }}; println(data[pos])"
        ));
        let d = check(&src).unwrap_err();
        assert_eq!(d.code, "E104");
        assert_eq!(d, emit_llvm(&src).unwrap_err());
        assert!(d.related.is_empty(), "{d:?}");
    }
    for body in [
        "pos := raw.IndexByte(data,42); pos = 0; println(data[pos])",
        "pos := raw.IndexByte(data,42); if n==0 {pos=0}; println(data[pos])",
        "pos := raw.IndexByte(data,42); pos = n; println(data[pos])",
    ] {
        emit_llvm(&program(body)).unwrap();
    }
}

#[test]
fn computed_uses_explain_the_search_result_and_the_final_number() {
    for (tail, code, final_number) in [
        ("println(pat[p*2])", "E104", 4),
        ("println(1/(2-p))", "E107", 0),
        ("println(1%(p-p))", "E107", 0),
        ("v := pat[:p+2]", "E104", 4),
        ("v := data[p-3:]", "E104", -1),
        ("v := uint32(p-4)", "E105", -2),
        ("data[1]=p*128", "E105", 256),
        ("data=append(data,1-p)", "E105", -1),
        ("println(raw.IndexByte(data,p+254))", "E105", 256),
        ("q := uint32(p); q--; println(1/(int(q)-1))", "E107", 0),
        ("q := p*2; q--; println(pat[q])", "E104", 3),
    ] {
        let src = program(&format!("p := raw.LastIndexByte(pat,0)\n{tail}"));
        let d = check(&src).expect_err(tail);
        assert_eq!(d, emit_llvm(&src).unwrap_err());
        assert_eq!((d.code, d.span.line), (code, 9), "{tail}: {d}");
        assert_eq!(d.related.len(), 1, "{tail}: {d:?}");
        let (at, cause) = &d.related[0];
        assert_eq!((at.line, at.column), (8, 10));
        assert!(cause.contains("bytes.LastIndexByte returns 2"), "{cause}");
        assert!(
            cause.ends_with(&format!("evaluates to {final_number}")),
            "{cause}"
        );
    }

    let src = program("p := raw.LastIndexByte(pat,0); q := text.Index(s,\"x\"); println(1/(p-q))");
    let d = check(&src).unwrap_err();
    assert_eq!(d.code, "E107");
    assert!(d.related.is_empty(), "{d:?}");
    let src = program(
        "p := raw.LastIndexByte(pat,0); data[1]=p+253; println(data[p-1]); println(1/(p+1))",
    );
    emit_llvm(&src).unwrap();
}

#[test]
fn slice_notes_preserve_the_initial_literal_and_the_computed_endpoint() {
    let src = include_str!("../../../tests/fail/search-split.gown");
    let d = check(src).unwrap_err();
    assert_eq!(d.code, "E104");
    assert_eq!(d.related.len(), 2);
    assert_eq!((d.related[0].0.line, d.related[1].0.line), (6, 7));
    assert!(d.related[1].1.contains("strings.LastIndexByte returns 4"));
    assert_eq!(d, emit_llvm(src).unwrap_err());
    let calls = r#"package main
import "strings"
func part(s &string, start, size int) &string { return s[start:start+size] }
func main() {
    s := "λx"
    p := strings.Index(s,"x")
    println(part(s, 1+1, p+1))
}"#;
    let d = check(calls).unwrap_err();
    assert_eq!(d.code, "E104");
    assert_eq!(d.related.len(), 2, "{d:?}");
    assert_eq!(d.related[0].0.line, 7);
    assert_eq!(d.related[1].0.line, 6);
    assert_eq!(d, emit_llvm(calls).unwrap_err());
    emit_llvm(&calls.replace("p+1", "p-1")).unwrap();
}

#[test]
fn ambiguity_survives_further_arithmetic() {
    for body in [
        "p := raw.LastIndexByte(pat,0); q := text.Index(s,\"x\"); z := p - q; println(1/(z+p-2))",
        "p := raw.LastIndexByte(pat,0); q := p; if n == 0 { q = 2 }; println(1/(q-p))",
        "q := text.Index(s,\"x\"); if n == 0 { q = raw.LastIndexByte(pat,0) }; println(1/(q-text.Index(s,\"x\")))",
    ] {
        let src = program(body);
        let d = check(&src).unwrap_err();
        assert_eq!(d.code,"E107");
        assert!(d.related.is_empty(),"{d:?}");
        assert_eq!(d,emit_llvm(&src).unwrap_err());
    }
}

#[test]
fn each_invalid_dimension_keeps_the_call_that_set_it() {
    for statement in [
        "v := pat[p:1]",
        "v := pat[2:p-1]",
        "a := make([]int, p-3)",
        "a := make([]byte, 1, p-3)",
        "a := make([]int, p, 1)",
        "a := make([]byte, 3, p)",
    ] {
        let src = program(&format!("p := raw.LastIndexByte(pat,0)\n{statement}"));
        let d = check(&src).expect_err(statement);
        assert!(
            d.related
                .iter()
                .any(|(at, note)| at.line == 8 && note.contains("LastIndexByte returns 2")),
            "{statement}: {d:?}"
        );
        assert_eq!(d, emit_llvm(&src).unwrap_err());
    }
}

#[test]
fn fresh_zeros_have_constant_space_search_results() {
    for (expr, expected) in [
        ("raw.IndexByte(z,0)", 0),
        ("raw.LastIndexByte(z,0)", 4),
        ("raw.IndexByte(z[1:],1)", -1),
        ("raw.LastIndexByte(z[:0],0)", -1),
        ("raw.Index(z,pat)", -1),
        ("raw.LastIndex(z,pair)", 3),
        ("raw.Count(z,pair)", 2),
        ("raw.Count(z,pair[:0])", 6),
        ("raw.Count(pair,z)", 0),
        ("raw.Compare(z,pair)", 1),
        ("raw.Compare(pair,z)", -1),
        ("raw.Compare(pat,z)", 1),
        ("raw.Compare(z,pat)", -1),
        ("raw.Index(mixed,pair)", 1),
        ("raw.LastIndex(mixed,pair)", 4),
        ("raw.Count(mixed,pair)", 2),
        ("raw.Count(mixed,pair[:0])", 7),
    ] {
        let init = "z := make([]byte,5,8); pair := make([]byte,2); mixed := []byte{1,0,0,0,0,0}";
        let body = format!("{init}; println(1/({expr}-({expected})))");
        reject(&program(&body), "E107");
        check(&program(&body.replace("1/(", "1/(1+"))).unwrap();
    }
    for body in [
        "z := make([]byte,n); println(data[raw.Index(z,pat)])",
        "z := make([]byte,n); println(data[raw.LastIndexByte(z,255)])",
        "z := make([]byte,1152921504606846975); println(z[raw.Count(z,z[:0])])",
        "z := make([]byte,1152921504606846975); println(z[raw.LastIndexByte(z,0)+1])",
        "z := make([]byte,1152921504606846975); println(data[raw.Index(data,z)])",
        "z := make([]byte,n); println(data[raw.Compare(z,pat)])",
    ] {
        reject(&program(body), "E104");
    }
    for body in [
        "z := make([]byte,n); println(1/raw.Count(z,pat))",
        "z := make([]byte,n); println(1/(raw.Compare(pat,z)-1))",
        "z := make([]byte,1152921504606846975); println(1/(raw.Count(z,z[:3])-384307168202282325))",
    ] {
        reject(&program(body), "E107");
    }
    for body in [
        "z := make([]byte,n); println(data[raw.Index(z,pat[:1])])",
        "z := make([]byte,n); println(1/raw.IndexByte(z,0))",
        "z := make([]byte,5); z[1]=255; println(data[raw.Index(z,pat)])",
        "z := make([]byte,5); change(&mut z); println(1/raw.IndexByte(z,0))",
        "z := make([]byte,5); println(data[raw.IndexByte(z,n)])",
        "z := make([]byte,5); if n == 0 { z[0]=1 }; println(1/raw.IndexByte(z,0))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn zero_filled_lengths_remain_symbolic_until_storage_changes() {
    let src = |body: &str| program(&format!("z := make([]byte,n); unit := []byte{{0}}; {body}"));
    for body in [
        "println(z[raw.Count(z,unit)])",
        "println(z[raw.Count(z,unit[:0])])",
        "println(z[raw.LastIndex(z,unit)+1])",
        "println(z[raw.LastIndexByte(z,0)+1])",
        "last := raw.LastIndexByte(z,0); v := z[:last+2]",
        "end := raw.Count(z,unit); z[0]=5; println(z[end])",
        "view := z[2:]; end := raw.Count(view, unit); println(view[end])",
        "view := z[:]; end := raw.Count(view,unit[:0])-1; println(z[end])",
        "one := make([]byte,1); last := raw.LastIndex(z,one); println(z[last+1])",
        "otherZ := raw.Clone(z); count := raw.Count(z,unit); println(otherZ[count])",
        "dst := make([]int,raw.Count(z,unit)); println(dst[len(z)])",
    ] {
        reject(&src(body), "E104");
    }
    for body in [
        "otherZ := raw.Clone(z); println(1/raw.Compare(z,otherZ))",
        "otherZ := make([]byte,n); println(1/raw.Index(z,otherZ))",
        "otherZ := make([]byte,n); println(1/(raw.Count(z,otherZ)-1))",
        "otherZ := make([]byte,len(z)); println(1/raw.LastIndex(otherZ,z))",
    ] {
        reject(&src(body), "E107");
    }
    for body in [
        "println(z[raw.LastIndexByte(z,0)])",
        "println(z[raw.LastIndex(z,unit)])",
        "println(z[raw.Count(z,unit)-1])",
        "end := raw.Count(z,unit); z=append(z,1); println(z[end])",
        "end := raw.Count(z,unit); z=[]byte{1,2}; println(z[end])",
        "x := make([]byte,n); x[0]=1; println(1/raw.Compare(z,x))",
        "x := make([]byte,n+1); println(1/raw.Compare(z,x))",
        "n++; x := make([]byte,n); println(1/raw.Compare(z,x))",
        "z[0]=1; println(z[raw.Count(z,unit)])",
        "println(z[raw.Count(z,pat)])",
    ] {
        emit_llvm(&src(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn one_byte_patterns_respect_sparse_offsets_edits_and_unknown_values() {
    let bad = include_str!("../../../tests/fail/byte-pattern-count.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 11));
    assert!(d
        .related
        .iter()
        .any(|(at, note)| at.line == 10 && note.contains("bytes.Count returns 1")));
    emit_llvm(&bad.replace("n - 1", "n + 1")).unwrap();
    let src = |body: &str| {
        program(&format!("x:=make([]byte,7); x[0]=255; x[2]=255; x[5]=255; unit:=make([]byte,3); unit[1]=255; {body}"))
    };
    for (expr, want) in [
        ("raw.Index(x[1:6],unit[1:2])", 1),
        ("raw.LastIndex(x[1:6],pat[1:2])", 4),
        ("raw.Count(x[1:6],unit[1:2])", 2),
        ("raw.Count(x[1:6],unit[2:])", 3),
        ("raw.Count(x[1:6],pat[:1])", 3),
        ("raw.Count(x[1:6],pat[1:2])", 2),
        ("raw.Count(x[:0],unit[1:2])", 0),
        ("raw.LastIndex(x[1:2],unit[1:2])", -1),
        ("raw.Index(data,unit[1:2])", 1),
        ("raw.Count(data,unit[1:2])", 2),
    ] {
        reject(&src(&format!("println(1/({expr}-({want})))")), "E107");
        emit_llvm(&src(&format!("println(1/({expr}-({want})+1))"))).unwrap();
    }
    reject(&src("println(x[raw.Index(x[3:5],unit[1:2])])"), "E104");
    for body in [
        "x[3]=n; println(1/(raw.Index(x[1:],unit[1:2])-1))",
        "x[3]=n; println(1/(raw.LastIndex(x,unit[1:2])-5))",
        "x[3]=n; println(1/(raw.Count(x[:3],unit[1:2])-2))",
        "hits:=raw.Count(x,unit[1:2]); x[2]=1; unit[1]=7; println(1/(hits-3))",
        "z:=make([]byte,1152921504606846975); z[4]=7; println(1/(raw.Count(z,pat[:1])-1152921504606846974))",
        "z:=make([]byte,1); println(1/(raw.Count(x,z)-4))",
    ] {
        reject(&src(body), "E107");
    }
    for body in [
        "x[3]=n; println(1/(raw.Count(x,unit[1:2])-3))",
        "x[1]=n; println(1/(raw.Index(x[1:],unit[1:2])-1))",
        "x[6]=n; println(1/(raw.LastIndex(x,unit[1:2])-5))",
        "unit[1]=n; println(1/(raw.Count(x,unit[1:2])-3))",
        "unit[1]=7; println(1/(raw.Count(x,unit[1:2])-3))",
        "println(1/(raw.Count(x,unit[n:n+1])-3))",
        "println(1/(raw.Count(x,unit[1:])-3))",
    ] {
        emit_llvm(&src(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}
