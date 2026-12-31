use gownc::{check, emit_llvm};

fn source(body: &str) -> String {
    format!(
        r#"package main
import a "encoding/ascii85"
func run(n int) {{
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
fn reject_short_scratch_space_before_emission() {
    let short = include_str!("../../../tests/fail/ascii85-short.gown");
    reject(short, "E104");
    let d = check(short).unwrap_err();
    assert_eq!(d.span.line, 8);
    assert!(d.message.contains("at least 10 bytes"), "{d}");
    for body in [
        "s:=make([]byte,1); d:=make([]byte,4); a.Encode(&mut d,s)",
        "s:=make([]byte,8); d:=make([]byte,5); a.Encode(&mut d,s)",
        "s:=make([]byte,8); s[3]=1; d:=make([]byte,9); a.Encode(&mut d,s)",
        "s:=make([]byte,9); s[4]=1; d:=make([]byte,9); a.Encode(&mut d,s[1:])",
        "s:=make([]byte,1000000000000); d:=make([]byte,8); a.Encode(&mut d,s)",
        "s:=make([]byte,4); d:=make([]byte,n,4); a.Encode(&mut d,s)",
    ] {
        reject(&source(body), "E104");
    }
}

#[test]
fn compressed_or_unknown_groups_keep_valid_destinations() {
    emit_llvm(include_str!("../../../tests/pass/go-ascii85.gown")).unwrap();
    for body in [
        "s:=make([]byte,0); d:=make([]byte,0); a.Encode(&mut d,s)",
        "s:=make([]byte,8); d:=make([]byte,6); a.Encode(&mut d,s)",
        "s:=[]byte{0,0,0,0,42}; d:=make([]byte,6); a.Encode(&mut d,s)",
        "s:=make([]byte,9); s[0]=1; d:=make([]byte,6); a.Encode(&mut d,s[1:])",
        "s:=make([]byte,8); s[2]=n; d:=make([]byte,6); a.Encode(&mut d,s)",
        "s:=make([]byte,n); d:=make([]byte,0); a.Encode(&mut d,s)",
    ] {
        check(&source(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn destination_is_exclusive_and_input_is_borrowed() {
    for (call, code) in [
        ("a.Encode(d,s)", "E203"),
        ("a.Encode(&mut d,d)", "E201"),
        ("a.Decode(&mut d,d,true)", "E201"),
        ("saved:=s; a.Encode(&mut d,s)", "E204"),
    ] {
        let body = format!("d:=make([]byte,10); s:=make([]byte,4); {call}");
        reject(&source(&body), code);
    }
}
