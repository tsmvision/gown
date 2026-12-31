use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn integer_decoding_requires_an_exclusive_target() {
    let src = include_str!("../../../tests/pass/go-asn1.gown");
    let ir = emit_llvm(src).unwrap();
    for name in ["parseTagAndLength", "Unmarshal", "Marshal"] {
        assert!(ir.contains(&format!("@gown.asn1.{name}(")));
    }
    let bad = include_str!("../../../tests/fail/asn1-target.gown");
    let err = check(bad).unwrap_err();
    assert_eq!((err.code, err.span.line), ("E203", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), err);
    let fixed = bad.replace("data, n", "data, &mut n");
    check_with(
        &fixed,
        Options {
            profile: Profile::Alloc,
            ..Default::default()
        },
    )
    .unwrap();
    let wrong = fixed.replace("var n int", "var n string");
    let err = check(&wrong).unwrap_err();
    assert_eq!(err.code, "E102");
    assert_eq!(emit_llvm(&wrong).unwrap_err(), err);
}
