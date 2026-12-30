use gownc::{check, emit_llvm};

fn reject(body: &str, code: &str) {
    let src = format!("package main\nfunc main() {{ {body} }}");
    let err = check(&src).expect_err(body);
    assert_eq!(err.code, code, "{body}: {err}");
    assert_eq!(emit_llvm(&src).unwrap_err(), err, "{body}");
}

#[test]
fn limits_and_conversions_are_checked_for_all_widths() {
    for (name, min, max) in [
        ("byte", 0i128, 255i128),
        ("uint8", 0, 255),
        ("int8", -128, 127),
        ("uint16", 0, 65535),
        ("int16", -32768, 32767),
        ("uint32", 0, 4294967295),
        ("int32", -2147483648, 2147483647),
        ("uint64", 0, u64::MAX as i128),
        ("int64", i64::MIN as i128, i64::MAX as i128),
    ] {
        let src=format!("package main\nconst top = {name}({max})\nfunc main() {{ var x {name} = {min}; x = top; println(x) }}");
        emit_llvm(&src).unwrap_or_else(|d| panic!("{src}: {d}"));
        if name != "uint64" {
            reject(&format!("var x {name} = {}", max + 1), "E102");
            reject(&format!("n := {}; println({name}(n))", max + 1), "E105");
        }
        if name != "int64" {
            reject(&format!("println({name}({}))", min - 1), "E102");
            reject(&format!("n := {}; println({name}(n))", min - 1), "E105");
        }
        reject(&format!("println({name}({max}) + 1)"), "E106");
    }
    reject("println(18446744073709551616)", "E001");
    reject(
        "println(uint64(18446744073709551615) * 18446744073709551615)",
        "E106",
    );
    reject("println(int8(1) << 7)", "E106");
    reject("println(int16(1) + uint16(2))", "E102");
    reject("n:=uint64(1) << 63; println(int(n))", "E105");
    reject("var n uint8 = 255; n++; println(1 / int(n))", "E107");
    reject("var n int8 = -128; println(1 / int(n >> 8 + 1))", "E107");
}

#[test]
fn widths_reach_output_aggregate_alignment_division_and_shifts() {
    let src = include_str!("../../../examples/widths.gown");
    let ir = emit_llvm(src).unwrap();
    for op in [
        "i8, i16, i64",
        "[2 x i16]",
        "trunc i64",
        "sext i8",
        "ashr i8",
        "shl i8",
        "sdiv i16",
        "srem i16",
        "icmp ugt i64",
        "udiv i64",
        "urem i64",
        "lshr i64",
        "@.unsigned",
        "%llu",
    ] {
        assert!(ir.contains(op), "{op}");
    }
    let calls="package main\nfunc f(x int8, y uint16, z uint64) { println(uint8(x)); println(int8(y)); println(int32(z)); println(uint64(x)) }\nfunc main() {}";
    let ir = emit_llvm(calls).unwrap();
    assert!(
        ir.contains("icmp sge i8") && ir.contains("icmp ule i16") && ir.contains("icmp ule i64")
    );
    assert_eq!(ir.matches("call void @llvm.trap()").count(), 4);
}

#[test]
fn widths_preserve_loans_and_disallow_implicit_narrowing() {
    let src="package main\nfunc inc(x &mut byte){ *x++ }\nfunc main(){ var x uint8 = 1; inc(&mut x); ch:=make(chan uint8,1); ch <- x; println(<-ch) }";
    emit_llvm(src).unwrap();
    reject("x:=int16(3); var y int8 = x", "E102");
    reject("x := [2]byte{1,2}; r := &x[0]; x[0]++; println(*r)", "E201");
    reject("x:=[]byte{1}; y:=append(x,byte(7)); println(x[0])", "E204");
    reject("x:=[]byte{1}; var b byte = x[0]", "E102");
    reject("x:=[]int{1}; x[0]=uint8(1)", "E102");
    let c = "package main\nextern \"C\" { func narrow(x byte) int }\nfunc main() {}";
    let d = check(c).unwrap_err();
    assert_eq!(d.code, "E301");
    assert_eq!(d, emit_llvm(c).unwrap_err());
}
