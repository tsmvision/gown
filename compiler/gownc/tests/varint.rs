use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        r#"package main
import b "encoding/binary"
func probe(x int, u uint64) {{
    {body}
}}
func main() {{}}"#
    )
}

fn reject(body: &str, code: &str) {
    let source = program(body);
    let d = check(&source).expect_err(body);
    assert_eq!(d.code, code, "{body}: {d}");
    assert_eq!(emit_llvm(&source).unwrap_err(), d);
}

#[test]
fn lengths_use_the_actual_value_and_the_initialized_extent() {
    for (op, value, size) in [
        ("Varint", "-64", 1),
        ("Varint", "63", 1),
        ("Varint", "64", 2),
        ("Varint", "-65", 2),
        ("Varint", "-9223372036854775808", 10),
        ("Varint", "9223372036854775807", 10),
        ("Uvarint", "0", 1),
        ("Uvarint", "128", 2),
        ("Uvarint", "16384", 3),
        ("Uvarint", "18446744073709551615", 10),
    ] {
        let put =
            |n| format!("buf:=make([]byte, {n}, b.MaxVarintLen64); b.Put{op}(&mut buf, {value})");
        check(&program(&put(size))).unwrap();
        reject(&put(size - 1), "E104");
    }
    reject("var p []byte; b.PutUvarint(&mut p,u)", "E104");
    check(&program("p:=make([]byte,1); b.PutVarint(&mut p,x)")).unwrap();
    check(&program("p:=make([]byte,2); b.PutUvarint(&mut p[1:],127)")).unwrap();
    reject("p:=make([]byte,2); b.PutUvarint(&mut p[1:],128)", "E104");
}

#[test]
fn written_and_appended_bytes_inform_following_checks() {
    reject(
        "p:=make([]byte,2); n:=b.PutVarint(&mut p,64); println(p[n])",
        "E104",
    );
    reject("p:=b.AppendUvarint([]byte{1},128); println(p[3])", "E104");
    reject(
        "p:=make([]byte,2); b.PutVarint(&mut p,-1); v,n:=b.Varint(p); println(p[v])",
        "E104",
    );
    reject("p:=[]byte{128,0}; v,n:=b.Uvarint(p); println(p[n])", "E104");
    reject(
        "p:=[]byte{128,128,128,128,128,128,128,128,128,2}; v,n:=b.Uvarint(p); println(p[n])",
        "E104",
    );
    // Incomplete input returns a zero count. An unknown write invalidates
    // previous exact contents. Do not infer an incorrect invalid access.
    check(&program("p:=[]byte{128}; v,n:=b.Uvarint(p); println(p[n])")).unwrap();
    check(&program(
        "p:=[]byte{1}; b.PutVarint(&mut p,x); v,n:=b.Varint(p); println(p[v])",
    ))
    .unwrap();
}

#[test]
fn argument_modes_and_private_helpers_are_checked_before_emission() {
    reject("p:=[]byte{0}; b.PutVarint(p,1)", "E203");
    reject(
        "p:=[]byte{0}; r:=&p; b.PutVarint(&mut p,1); println(len(r))",
        "E201",
    );
    reject(
        "p:=[]byte{0}; v:=b.AppendVarint(p,1); println(p[0])",
        "E204",
    );
    reject("b.zigzag(1)", "E101");
    reject("b.unzigzag(1)", "E101");
    let ir = emit_llvm(include_str!("../../../tests/pass/go-varint.gown")).unwrap();
    for name in ["Varint", "Uvarint"] {
        for prefix in ["", "Put", "Append", "Read"] {
            assert!(ir.contains(&format!("@gown.binary.{prefix}{name}(")));
        }
    }
}
