use gownc::{check, emit_llvm};

fn reject(body: &str, code: &str) {
    let src = format!("package main\nfunc main(){{ {body} }}");
    let d = check(&src).expect_err(body);
    assert_eq!(code, d.code, "{body}: {d}");
    assert_eq!(d, emit_llvm(&src).unwrap_err());
}

#[test]
fn ieee_arithmetic_and_checked_conversions() {
    let src = include_str!("../../../examples/floats.gown");
    let ir = emit_llvm(src).unwrap();
    for op in [
        "fmul float",
        "fdiv float",
        "fadd double",
        "fdiv double",
        "fcmp une",
        "fptosi double",
        "fpext float",
        "fcmp ogt",
        "fcmp olt",
    ] {
        assert!(ir.contains(op), "{op}");
    }
    assert!(!ir.contains(" fast "));
    assert!(!ir.contains("@calloc"));
    let cast="package main\nfunc cvt(x float32,y uint64) uint64 { return uint64(x+float32(y)) }\nfunc main(){}";
    let ir = emit_llvm(cast).unwrap();
    assert!(ir.contains("uitofp i64") && ir.contains("fptoui float"));
}

#[test]
fn float_literals_obey_exponent_range_and_integer_only_operators() {
    for x in ["1e", "1.0E+", ".5e-"] {
        reject(&format!("println({x})"), "E001");
    }
    for x in [
        "1.5 | 2",
        "1.0 % 2",
        "1.0 & 3",
        "1.0 << 1",
        "2 >> 1.0",
        "^2.0",
        "boolValue + 1.0",
    ] {
        reject(&format!("boolValue:=false; println({x})"), "E102");
    }
    for x in [
        "int(3.5)",
        "byte(-1.0)",
        "uint64(1e20)",
        "int8(128.0)",
        "int64(9223372036854775808.0)",
    ] {
        reject(&format!("println({x})"), "E102");
    }
    reject("println(1.0 / 0.0)", "E107");
    reject("println(1.0e309)", "E106");
    reject("println(float32(1e39))", "E106");
    reject("x:=128.0; println(int8(x))", "E105");
    reject("x:=0.0; println(int(x/x))", "E105");
    reject("x:=0.0; println(int(1.0/x))", "E105");
    reject("x:=1.0; r:=&x; x=2.5; println(*r)", "E201");
    check("package main\nconst B=float32(2.5)\nconst A=-B*2\nfunc main(){ var x float32=1.25; println(x+A) }").unwrap();
}

#[test]
fn text_conversion_owns_only_the_output_and_private_helpers_stay_private() {
    for src in [
        include_str!("../../../examples/decimal.gown"),
        include_str!("../../../tests/pass/go-decimals.gown"),
    ] {
        let ir = emit_llvm(src).unwrap();
        assert!(ir.contains("@.decimal.powers = private constant [696 x"));
        assert!(ir.contains("call i64 @gown.strconv.uscale"));
        assert!(ir.contains("call %buf @gown.internal.finishDecimal"));
        assert!(!ir.contains("@strchr("));
        assert!(
            ir.contains("@gown.internal.readDecimal") && ir.contains("@gown.internal.printDecimal")
        );
    }
    let src="package main\nimport \"strconv\"\nfunc main(){ println(strconv.readDecimal(\"12.5\",64)) }";
    assert_eq!("E101", check(src).unwrap_err().code);
    let forged = "package main\nimport \"strconv\"\nfunc main(){ bytes := []byte{255}; println(strconv.finishDecimal(bytes)) }";
    assert_eq!("E101", check(forged).unwrap_err().code);
    assert_eq!(check(forged).unwrap_err(), emit_llvm(forged).unwrap_err());
}
