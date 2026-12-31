use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn pem_transfers_payloads_and_borrows_input_and_writer() {
    let source = include_str!("../../../tests/pass/go-pem.gown");
    let ir = emit_llvm(source).unwrap();
    for name in ["getLine", "Decode", "Encode", "EncodeToMemory"] {
        assert!(ir.contains(&format!("@gown.pem.{name}(")));
    }
    let alias = "package main\nimport p \"encoding/pem\"\nfunc main() { b := []byte{}; name, headers, payload, _ := p.Decode(b); data := p.EncodeToMemory(name, headers, payload) }";
    check_with(
        alias,
        Options {
            profile: Profile::Alloc,
            ..Default::default()
        },
    )
    .unwrap();
    let core = Options {
        profile: Profile::Core,
        ..Default::default()
    };
    assert_eq!(check_with(alias, core).unwrap_err().code, "E302");
    let bad = include_str!("../../../tests/fail/pem-moved.gown");
    let e = check(bad).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E204", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), e);
    let no_write = source.replace("pem.Encode(&mut w,", "pem.Encode(w,");
    let err = check(&no_write).unwrap_err();
    assert_eq!(err.code, "E203");
    assert_eq!(emit_llvm(&no_write).unwrap_err(), err);
}
