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
