use gownc::{check, emit_llvm};

fn source(body: &str) -> String {
    format!(
        r#"package main
import (
    b "encoding/base64"
    "errors"
)
func run(n int) {{
    {body}
}}
func main() {{}}"#
    )
}

fn reject(src: &str, code: &str) {
    let problem = check(src).expect_err(src);
    assert_eq!(problem.code, code, "{src}: {problem}");
    assert_eq!(emit_llvm(src).unwrap_err(), problem);
}

#[test]
fn bundled_alphabets_keep_canonical_symbols_and_owned_results() {
    let ir = emit_llvm(include_str!("../../../tests/pass/go-base64.gown")).unwrap();
    for object in [
        "StdEncoding",
        "URLEncoding",
        "RawStdEncoding",
        "RawURLEncoding",
    ] {
        for method in [
            "Encode",
            "EncodeToString",
            "EncodedLen",
            "AppendEncode",
            "AppendDecode",
            "Decode",
            "DecodeString",
            "DecodedLen",
        ] {
            assert!(ir.contains(&format!("@gown.base64.{object}.{method}(")));
        }
    }
    for body in [
        "b.StdEncoding.DecodedLen(4)",
        "var pos b.CorruptInputError; errors.As(nil, &mut pos); println(int(pos))",
        "s:=make([]byte,6); d:=make([]byte,8); b.URLEncoding.Encode(&mut d,s); s[0]=0",
        "s:=[]byte{90,103,61,61}; d:=make([]byte,1); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65,61}; d:=make([]byte,0); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65,61}; d:=make([]byte,0); b.RawStdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65,65}; s[2]=n; d:=make([]byte,0); b.RawStdEncoding.Decode(&mut d,s)",
        "s:=[]byte{45,95,56,61}; d:=make([]byte,0); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65,65,65}; s[2]=n; d:=make([]byte,0); b.StdEncoding.Decode(&mut d,s)",
    ] {
        let ir = emit_llvm(&source(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
        assert!(!ir.contains("@gown.b."));
    }
}

#[test]
fn reject_only_proven_short_buffers_and_require_exclusive_destinations() {
    let short = include_str!("../../../tests/fail/base64-short.gown");
    reject(short, "E104");
    assert_eq!(check(short).unwrap_err().span.line, 8);
    for body in [
        "s:=make([]byte,4); d:=make([]byte,7); b.StdEncoding.Encode(&mut d,s)",
        "s:=make([]byte,1); d:=make([]byte,3); b.URLEncoding.Encode(&mut d,s)",
        "s:=[]byte{90,103,61,61}; d:=make([]byte,0); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{45,95,56,61}; d:=make([]byte,1); b.URLEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,13,10,65,65,65,64}; d:=make([]byte,2); b.StdEncoding.Decode(&mut d,s)",
        "d:=make([]byte,b.StdEncoding.EncodedLen(3)); d[4]=1",
        "d:=make([]byte,b.URLEncoding.DecodedLen(4)); d[3]=1",
        "s:=[]byte{65,65,61,10,61}; d:=make([]byte,0); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65,65,61,65}; d:=make([]byte,1); b.StdEncoding.Decode(&mut d,s)",
        "s:=[]byte{65,65}; d:=make([]byte,0); b.RawStdEncoding.Decode(&mut d,s)",
        "s:=[]byte{45,95,56}; d:=make([]byte,1); b.RawURLEncoding.Decode(&mut d,s)",
        "s:=[]byte{8}; d:=make([]byte,1); b.RawURLEncoding.Encode(&mut d,s)",
        "d:=make([]byte,b.RawStdEncoding.EncodedLen(1)); d[2]=1",
        "d:=make([]byte,b.RawURLEncoding.DecodedLen(3)); d[2]=1",
    ] {
        reject(&source(body), "E104");
    }
    for (body, code) in [
        ("b.StdEncoding.Encode(d,s)", "E203"),
        ("b.StdEncoding.Decode(&mut d,d)", "E201"),
        (
            "view:=d[:]; b.URLEncoding.Encode(&mut d,s); println(len(view))",
            "E201",
        ),
        ("moved:=s; b.StdEncoding.Encode(&mut d,s)", "E204"),
        (
            "more:=b.RawStdEncoding.AppendEncode(d,s); println(len(d))",
            "E204",
        ),
        (
            "more,err:=b.URLEncoding.AppendDecode(d,s); println(len(d))",
            "E204",
        ),
        ("b.StdEncodingEncode(&mut d,s)", "E101"),
        ("b.URLEncoding.corrupt(0)", "E101"),
        ("b.corrupt(0)", "E101"),
        ("var pos b.CorruptInputError; errors.As(nil,pos)", "E203"),
    ] {
        reject(
            &source(&format!("d:=make([]byte,8); s:=make([]byte,4); {body}")),
            code,
        );
    }
}
