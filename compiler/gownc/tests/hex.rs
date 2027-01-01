use gownc::{check, emit_llvm};

fn source(body: &str) -> String {
    format!(
        r#"package main
import (h "encoding/hex"; "errors")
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
fn hex_uses_the_first_invalid_pair_and_the_exclusive_destination() {
    let example = include_str!("../../../tests/pass/go-hex.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("@gown.hex.Decode("));
    assert!(ir.contains("@gown.errors.As.hex("));
    assert!(ir.contains("@gown.hex.InvalidByteError.Error("));
    let renamed = example
        .replace("\"encoding/hex\"", "x \"encoding/hex\"")
        .replace("hex.", "x.");
    assert_eq!(ir, emit_llvm(&renamed).unwrap());
    let short = include_str!("../../../tests/fail/hex-short.gown");
    reject(short, "E104");
    assert_eq!(check(short).unwrap_err().span.line, 8);
    for body in [
        "d:=make([]byte,1); s:=[]byte{48,48,97}; h.Decode(&mut d,s)",
        "d:=make([]byte,0); s:=[]byte{97}; h.Decode(&mut d,s)",
        "d:=make([]byte,0); s:=[]byte{103,48}; h.Decode(&mut d,s)",
        "d:=make([]byte,1); s:=[]byte{48,70,49,103}; h.Decode(&mut d,s)",
        "d:=make([]byte,0); s:=[]byte{48,70}; s[1]=n; h.Decode(&mut d,s)",
        "var bad h.InvalidByteError; errors.As(h.ErrLength, &mut bad); println(int(bad))",
    ] {
        emit_llvm(&source(body)).unwrap();
    }
    for body in [
        "d:=make([]byte,0); s:=[]byte{65,102}; h.Decode(&mut d,s)",
        "d:=make([]byte,0); s:=[]byte{48,48,97}; h.Decode(&mut d,s)",
        "d:=make([]byte,0); s:=[]byte{48,48,103}; h.Decode(&mut d,s)",
        "d:=make([]byte,1); s:=[]byte{65,66,97,98,103,48}; h.Decode(&mut d,s)",
        "d:=make([]byte,h.EncodedLen(3)); d[6]=1",
        "d:=make([]byte,h.DecodedLen(5)); d[2]=1",
    ] {
        reject(&source(body), "E104");
    }
    for (body, code) in [
        ("h.Encode(d,s)", "E203"),
        ("h.Decode(&mut d,d)", "E201"),
        ("moved:=s; h.Encode(&mut d,s)", "E204"),
        ("result:=h.AppendEncode(d,s); println(len(d))", "E204"),
        ("result,err:=h.AppendDecode(d,s); println(len(d))", "E204"),
        ("h.corrupt(0)", "E101"),
        ("h.invalidByteMessage(0)", "E101"),
        ("var bad h.InvalidByteError; bad.Error(1)", "E102"),
        ("h.oddLength()", "E101"),
        ("var bad h.InvalidByteError; errors.As(nil,bad)", "E203"),
    ] {
        reject(
            &source(&format!("d:=make([]byte,8); s:=make([]byte,4); {body}")),
            code,
        );
    }
}

#[test]
fn dumper_keeps_the_writer_exclusive_through_its_last_use() {
    let src = include_str!("../../../tests/pass/go-dumper.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.hex.dumpWrite("));
    assert!(ir.contains("@gown.hex.dumpClose("));
    let conflict = include_str!("../../../tests/fail/dumper-loan.gown");
    reject(conflict, "E201");
    assert_eq!(check(conflict).unwrap_err().span.line, 11);
    let safe = conflict.replace("out.Pos = 1\n\td.Close()", "d.Close()\n\tout.Pos = 1");
    emit_llvm(&safe).unwrap();
    reject(&safe.replace("&mut out", "out"), "E203");
    reject(
        &safe.replace("d.Close()", "other := d; other.Close()"),
        "E205",
    );
    reject(&safe.replace("d.Close()", "hex.dumpClose()"), "E101");
    reject(&safe.replace("d.Close()", "d.Write(0)"), "E102");
}

#[test]
fn stream_adapters_keep_the_endpoint_exclusive_until_their_last_use() {
    let sample = include_str!("../../../tests/pass/go-hex-stream.gown");
    let ir = emit_llvm(sample).unwrap();
    for symbol in ["NewEncoder", "NewDecoder", "streamRead", "streamWrite"] {
        assert!(ir.contains(&format!("@gown.hex.{symbol}(")));
    }
    for (bad, owner, adapter, action) in [
        (
            include_str!("../../../tests/fail/hex-reader-loan.gown"),
            "src",
            "decoder",
            "Read(&mut dst)",
        ),
        (
            include_str!("../../../tests/fail/hex-writer-loan.gown"),
            "dst",
            "encoder",
            "Write(data)",
        ),
    ] {
        reject(bad, "E201");
        assert_eq!(check(bad).unwrap_err().span.line, 12);
        let first = format!("{owner}.{action}");
        let last = format!("{adapter}.{action}");
        let good = bad.replace(&format!("{first}\n\t{last}"), &format!("{last}\n\t{first}"));
        emit_llvm(&good).unwrap();
        reject(
            &good.replace(&format!("&mut {owner})"), &format!("{owner})")),
            "E203",
        );
        reject(
            &good.replace(&last, &format!("m := {adapter}; m.{action}")),
            "E205",
        );
        reject(&good.replace(&last, &format!("defer {last}")), "E206");
    }
    for helper in ["streamRead", "streamWrite"] {
        reject(&source(&format!("h.{helper}()")), "E101");
    }
}
