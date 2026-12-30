use gownc::{
    check, check_with, emit_llvm, emit_llvm_with, emit_llvm_with_packages, is_local_package_path,
    Options, Package, Profile,
};

fn program(body: &str) -> String {
    format!(
        r#"package main
import order "encoding/binary"
func run(n int) {{
    data := make([]byte, 8)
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
fn byte_order_calls_take_a_shared_argument_and_return_a_scalar() {
    emit_llvm(include_str!("../../../examples/byte-order.gown")).unwrap();
    for order in ["LittleEndian", "BigEndian"] {
        for input in [
            "data",
            "&data",
            "data[2:6]",
            "data[1:]",
            "data[n:n+4]",
            "data[n:]",
        ] {
            let src = program(&format!(
                "v:=order.{order}.Uint32({input}); data[3]=17; println(int(v))"
            ));
            let ir = emit_llvm(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
            assert_eq!(
                ir.matches(&format!("call i32 @gown.binary.{order}.Uint32("))
                    .count(),
                1
            );
        }
    }
    emit_llvm(&program(
        "a:=data[1:]; b:=a[1:5]; x:=order.LittleEndian.Uint32(b); data[3]=7",
    ))
    .unwrap();
    reject(
        &program("a:=&mut data[1:]; x:=order.BigEndian.Uint32(data); a[0]=42"),
        "E201",
    );
    reject(
        &program("saved:=data; x:=order.LittleEndian.Uint32(data)"),
        "E204",
    );
}

#[test]
fn both_byte_orders_require_four_initialized_bytes_even_if_the_word_is_discarded() {
    let short = include_str!("../../../tests/fail/binary-short.gown");
    let d = check(short).unwrap_err();
    assert_eq!(emit_llvm(short).unwrap_err(), d);
    assert_eq!((d.code, d.span.line, d.span.column), ("E104", 7, 41));
    assert_eq!(d.related[0].0.line, 6);
    assert!(d.message.contains("requires 4 bytes"));
    for order in ["LittleEndian", "BigEndian"] {
        for len in 0..4 {
            for arg in [format!("data[2:{}]", 2 + len), format!("data[n:n+{len}]")] {
                let src = program(&format!("order.{order}.Uint32({arg})"));
                reject(&src, "E104");
            }
        }
        reject(
            &program(&format!("var zero []byte; order.{order}.Uint32(zero)")),
            "E104",
        );
        reject(
            &program(&format!(
                "short:=make([]byte,n,3); order.{order}.Uint32(short)"
            )),
            "E104",
        );
    }
}

#[test]
fn package_selectors_cannot_call_private_helpers_or_bypass_typing() {
    for (body, code) in [
        ("order.LittleEndian.Uint32()", "E102"),
        ("order.LittleEndian.Uint32(data,data)", "E102"),
        ("x:=make([]int,5); order.BigEndian.Uint32(x)", "E102"),
        ("order.BigEndian.Uint32(&mut data)", "E102"),
        ("order.BigEndianUint32(data)", "E101"),
        ("order.Bad.Uint32(data)", "E101"),
        ("order.LittleEndian.Int32(data)", "E101"),
        ("data.BigEndian.Uint32(data)", "E101"),
        ("order.BigEndian.Uint32", "E002"),
        ("order.BigEndian.()", "E002"),
        ("order.LittleEndian.Uint32(", "E002"),
        ("order.BigEndian.Uint32[uint32](data)", "E002"),
        ("var signed int = order.LittleEndian.Uint32(data)", "E102"),
    ] {
        reject(&program(body), code);
    }
    let src = program("order.LittleEndian.Uint32(data)").replace("encoding/binary", "bytes");
    reject(&src, "E101");
}

#[test]
fn nested_package_methods_reach_the_expression_limit_before_type_checking() {
    let call = "order.BigEndian.Uint32(".repeat(512);
    let src = program(&format!("{call}data{}", ")".repeat(512)));
    reject(&src, "E002");
    assert!(check(&src).unwrap_err().message.contains("nesting limit"));
}

#[test]
fn nested_package_calls_inside_blocks_report_the_original_limit() {
    let name = "order.BigEndian.Uint32(";
    for blocks in [0, 20] {
        let src = program(&format!(
            "{}{}data{}{}",
            "if true { ".repeat(blocks),
            name.repeat(512),
            ")".repeat(512),
            " }".repeat(blocks)
        ));
        let d = check(&src).unwrap_err();
        assert_eq!(d.code, "E002");
        assert_eq!(d.span.line, 5);
        assert_eq!(d.message, "expression nesting limit reached");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
    // Calls within the limit still reach the signature check.
    reject(&program(&format!("{name}{name}data))")), "E102");
}

#[test]
fn binary_is_bundled_shared_across_packages_and_available_with_alloc() {
    assert!(!is_local_package_path("encoding/binary"));
    let src = program("v:=order.LittleEndian.Uint32(data)");
    let alloc = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    emit_llvm_with(&src, alloc).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..alloc
    };
    let d = check_with(&src, core).unwrap_err();
    assert_eq!(d.code, "E302");
    assert_eq!(d, emit_llvm_with(&src, core).unwrap_err());
    let files = [Package {
        path: "demo/codec",
        source: r#"package codec
import wire "encoding/binary"
func Read(p &[]byte) uint32 { return wire.LittleEndian.Uint32(p) }"#,
    }];
    let entry = r#"package main
import ("encoding/binary"; "demo/codec")
func main() {
    p:=[]byte{1,2,3,4}
    if codec.Read(p) != binary.LittleEndian.Uint32(p) { println(0) }
}"#;
    let ir = emit_llvm_with_packages(entry, Options::default(), &files).unwrap();
    assert_eq!(
        ir.matches("define internal i32 @gown.binary.LittleEndian.Uint32(")
            .count(),
        1
    );
}

#[test]
fn decoded_words_explain_invalid_arithmetic_and_indices() {
    let src = include_str!("../../../tests/fail/binary-value.gown");
    let d = check(src).unwrap_err();
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 10));
    assert_eq!(d.related[0].0.line, 8);
    assert!(d.related[0]
        .1
        .contains("binary.LittleEndian.Uint32 returns 2147483648"));
    for (order, value) in [("LittleEndian", 67_305_985i64), ("BigEndian", 16_909_060)] {
        let call = format!("order.{order}.Uint32");
        for init in [
            "a:=[]byte{19,1,2,3,4,17}; part:=a[1:]; word:=part[:4]",
            "data[1]=1; data[2]=2; data[3]=3; data[4]=4; word:=data[1:5]",
            "data[0]=n; data[7]=n; data[1]=1; data[2]=2; data[3]=3; data[4]=4; word:=data[1:]",
        ] {
            let prefix = format!("{init}; v:=int({call}(word));");
            reject(
                &program(&format!("{prefix} println(1/(v-{value}))")),
                "E107",
            );
            reject(&program(&format!("{prefix} println(data[v])")), "E104");
            emit_llvm(&program(&format!("{prefix} println(1/(v-{}))", value - 1))).unwrap();
        }
        reject(&program(&format!("println(1/int({call}(data)))")), "E107");
        reject(
            &program(&format!(
                "a:=[]byte{{255,255,255,255}}; println(1/(int({call}(a))-4294967295))"
            )),
            "E107",
        );
        reject(&program(&format!("a:=make([]byte,1000000000); a[999999996]=1; println(1/(int({call}(a[999999996:]))-{}))", if order=="LittleEndian" {1} else {16777216})), "E107");
    }
}

#[test]
fn decoded_words_follow_only_proven_bytes_across_writes_and_joins() {
    for order in ["LittleEndian", "BigEndian"] {
        let call = format!("order.{order}.Uint32(data[2:6])");
        for update in [
            "data[2]=n",
            "data[5]=n",
            "data[n]=1",
            "if n>0 {data[3]=1}",
            "for n>0 {data[2]=1; n--}",
            "part:=&mut data[1:7]; sub:=&mut part[1:]; sub[0]=n",
        ] {
            let src = program(&format!("{update}; println(1/int({call}))"));
            emit_llvm(&src).unwrap_or_else(|d| panic!("{src}: {d}"));
        }
        for update in [
            "data[1]=n; data[6]=n",
            "part:=&mut data[1:7]; part[1]=n; data[2]=0",
            "if n>0 {data[2]=n; data[2]=0} else {data[7]=3}",
        ] {
            reject(
                &program(&format!("{update}; println(1/int({call}))")),
                "E107",
            );
        }
    }
}

#[test]
fn writes_require_an_exclusive_destination_and_a_word() {
    emit_llvm(include_str!("../../../examples/write-word.gown")).unwrap();
    let src = include_str!("../../../tests/fail/binary-write-short.gown");
    let d = check(src).unwrap_err();
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    assert_eq!((d.code, d.span.line, d.span.column), ("E104", 7, 29));
    assert_eq!(d.related[0].0.line, 6);
    assert!(d.message.contains("destination has at most 3"));
    for order in ["LittleEndian", "BigEndian"] {
        let put = format!("order.{order}.PutUint32");
        for (body, code) in [
            ("put(data, 1)", "E203"),
            ("put(&data, 1)", "E102"),
            ("a:=data[:]; put(a, 1)", "E203"),
            ("moved:=data; put(&mut data, 1)", "E204"),
            ("a:=data[:]; put(&mut data[1:], 1); println(len(a))", "E201"),
            ("put(&mut data, n)", "E102"),
            ("put(&mut data, 4294967296)", "E102"),
            ("put(&mut data, -1)", "E102"),
            ("put(&mut data)", "E102"),
            ("put(&mut data, 1, 2)", "E102"),
            ("small:=make([]byte, n, 3); put(&mut small, 1)", "E104"),
            ("var empty []byte; put(&mut empty, 1)", "E104"),
        ] {
            reject(&program(&body.replace("put", &put)), code);
        }
        for n in 0..4 {
            reject(&program(&format!("{put}(&mut data[n:n+{n}], 1)")), "E104");
        }
        for body in [
            "put(&mut data, 4294967295)",
            "put(&mut data[n:], uint32(n))",
            "p:=&mut data[1:]; put(p, 1); data[1]=0",
            "a:=data[:]; println(len(a)); put(&mut data[1:5], 1)",
        ] {
            emit_llvm(&program(&body.replace("put", &put))).unwrap();
        }
    }
    reject(
        &program("order.LittleEndianPutUint32(&mut data, 1)"),
        "E101",
    );
}

#[test]
fn writes_update_the_selected_four_bytes_in_all_enclosing_views() {
    for (order, other, raw) in [
        ("LittleEndian", "BigEndian", [4, 3, 2, 1]),
        ("BigEndian", "LittleEndian", [1, 2, 3, 4]),
    ] {
        let put = format!("order.{order}.PutUint32");
        let prefix = format!("a:=&mut data[1:7]; b:=&mut a[1:]; {put}(b,16909060);");
        for (i, v) in raw.iter().enumerate() {
            for (base, start) in [("data", 2), ("a", 1), ("b", 0)] {
                let body = format!("{prefix} println(1/({base}[{}]-{v}))", start + i);
                reject(&program(&body), "E107");
            }
        }
        for (reader, value) in [(order, 16909060), (other, 67305985)] {
            let body =
                format!("{prefix} println(1/(int(order.{reader}.Uint32(data[2:]))-{value}))");
            reject(&program(&body), "E107");
        }
        for i in 0..8 {
            let src = program(&format!(
                "{put}(&mut data[2:], uint32(n)); println(1/data[{i}])"
            ));
            if (2..6).contains(&i) {
                emit_llvm(&src).unwrap();
            } else {
                reject(&src, "E107");
            }
        }
        for body in [
            "put(&mut data[n:n+4], 16909060); println(1/data[3])",
            "if n>0 {put(&mut data[1:], 16909060)}; println(1/data[3])",
            "p:=&mut data[1:]; put(&mut p[1:], uint32(n)); println(1/data[4])",
        ] {
            emit_llvm(&program(&body.replace("put", &put))).unwrap();
        }
    }
}

#[test]
fn dynamic_word_stores_preserve_literal_neighbors_and_hide_only_the_destination() {
    let bad = include_str!("../../../tests/fail/binary-neighbor.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 8));
    emit_llvm(&bad.replace("packet[5] - 88", "packet[5] - 87")).unwrap();
    for order in ["LittleEndian", "BigEndian"] {
        let write = format!("order.{order}.PutUint32");
        let read = format!("order.{order}.Uint32");
        for dst in ["&mut x[1:5]", "&mut x[1:]", "&mut mid[:4]"] {
            let view = if dst.contains("mid") {
                "mid:=&mut x[1:];"
            } else {
                ""
            };
            let start = format!("x:=[]byte{{99,0,0,0,0,88}}; {view} {write}({dst},uint32(n));");
            for i in 0..6 {
                let delta = [99, 0, 0, 0, 0, 88][i];
                let src = program(&format!("{start} println(42/(x[{i}]-{delta}))"));
                if i == 0 || i == 5 {
                    reject(&src, "E107");
                } else {
                    emit_llvm(&src).unwrap_or_else(|d| panic!("{src}: {d}"));
                }
            }
            emit_llvm(&program(&format!("{start} println(42/int({read}(x[1:])))"))).unwrap();
            reject(
                &program(&format!(
                    "{start} {write}(&mut x[1:],123); println(42/(int({read}(x[1:]))-123))"
                )),
                "E107",
            );
        }
        reject(&program(&format!("x:=[]byte{{0,0,0,0,0,0,0,0}}; {write}(&mut x[4:],uint32(n)); println(42/int({read}(x)))")), "E107");
    }
}

#[test]
fn appending_a_word_consumes_the_owner_and_rejects_live_borrows() {
    emit_llvm(include_str!("../../../examples/append-word.gown")).unwrap();
    let loan = include_str!("../../../tests/fail/binary-append-loan.gown");
    let d = check(loan).unwrap_err();
    assert_eq!(d, emit_llvm(loan).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E201", 8));
    for order in ["LittleEndian", "BigEndian"] {
        let append = format!("order.{order}.AppendUint32");
        for (body, code) in [
            ("next:=add(data,1); println(len(data))", "E204"),
            ("v:=data[:]; data=add(data,1); println(len(v))", "E201"),
            ("v:=&mut data[:]; data=add(data,1); v[0]=42", "E201"),
            ("x:=make([]int,3); y:=add(x,1)", "E102"),
            ("data=add(data,n)", "E102"),
            ("data=add(data,uint32(len(data)))", "E204"),
            ("data=add(data[:],1)", "E205"),
            ("data=add(&data,1)", "E205"),
            ("data=add(&mut data,1)", "E205"),
            ("v:=data[:]; data=add(v,1)", "E102"),
            ("data=add(data,4294967296)", "E102"),
            ("data=add(data,-1)", "E102"),
            ("data=add(data)", "E102"),
        ] {
            reject(&program(&body.replace("add", &append)), code);
        }
        let src = program(&format!(
            "v:=data[:]; w:=order.{order}.Uint32(v); data={append}(data,w); data[11]=1"
        ));
        emit_llvm_with(
            &src,
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            },
        )
        .unwrap();
        reject(
            &program(&format!("x:=order.{order}AppendUint32(data,1)")),
            "E101",
        );
    }
}

#[test]
fn appended_words_preserve_known_positions_and_follow_capacity_growth() {
    for (order, bytes) in [("LittleEndian", [4, 3, 2, 1]), ("BigEndian", [1, 2, 3, 4])] {
        let append = format!("order.{order}.AppendUint32");
        let setup = format!("x:=[]byte{{99}}; x={append}(x,16909060);");
        for (i, b) in bytes.iter().enumerate() {
            reject(
                &program(&format!("{setup} println(1/(x[{}]-{b}))", i + 1)),
                "E107",
            );
        }
        for term in [
            "x[0]-99".to_string(),
            "cap(x)-7".into(),
            "len(x)-5".into(),
            format!("int(order.{order}.Uint32(x[1:]))-16909060"),
        ] {
            reject(&program(&format!("{setup} println(1/({term}))")), "E107");
        }
        reject(&program(&format!("{setup} println(x[5])")), "E104");
        let dynamic = format!("x:=[]byte{{99}}; x={append}(x,uint32(n));");
        reject(&program(&format!("{dynamic} println(1/(x[0]-99))")), "E107");
        emit_llvm(&program(&format!("{dynamic} println(1/x[1])"))).unwrap();
        let cap = i64::MAX / 8;
        for spare in 0..=4 {
            let src = program(&format!(
                "x:=make([]byte,{},{cap}); x={append}(x,1)",
                cap - spare
            ));
            if spare == 4 {
                emit_llvm(&src).unwrap();
            } else {
                reject(&src, "E105");
            }
        }
    }
}

#[test]
fn known_length_overflow_is_invalid_for_every_dynamic_capacity() {
    let limit = i64::MAX / 8;
    for (ty, call, count) in [
        ("byte", "order.LittleEndian.AppendUint32(x, 1)", 4),
        ("byte", "order.BigEndian.AppendUint32(x, 1)", 4),
        ("byte", "append(x, 1)", 1),
        ("int", "append(x, 1)", 1),
        ("int", "append(x, 1, 2, 3, 4)", 4),
    ] {
        for spare in 0..=count {
            let len = limit - spare;
            let src = program(&format!("x:=make([]{ty},{len},n); x={call}"));
            if spare == count {
                emit_llvm(&src).unwrap();
            } else {
                let d = check(&src).expect_err(&src);
                assert_eq!(d, emit_llvm(&src).unwrap_err());
                assert_eq!(d.code, "E105");
                assert!(d.message.contains("would exceed"), "{d}");
            }
        }
    }
}

#[test]
fn saved_lengths_bound_the_grown_owner_and_expire_on_replacement() {
    let bad = include_str!("../../../tests/fail/append-saved-end.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line, d.span.column), ("E104", 8, 9));
    assert_eq!(d.related[0].0.line, 7);
    for call in [
        "binary.BigEndian.AppendUint32(data, 42)",
        "binary.LittleEndian.AppendUint32(data, 42)",
        "append(data, 1, 2, 3, 4)",
    ] {
        let src = bad.replace("binary.BigEndian.AppendUint32(data, 42)", call);
        for offset in 0..=6 {
            let test = src.replace("end + 4", &format!("end + {offset}"));
            if offset < 4 {
                emit_llvm(&test).unwrap_or_else(|d| panic!("{test}: {d}"));
            } else {
                reject(&test, "E104");
            }
        }
        let before = src.replace("end := len(data)", "end := len(data) + 4");
        reject(
            &before.replace("return data[end + 4]", "return data[end]"),
            "E104",
        );
        reject(
            &src.replace("return data", "copyEnd := end; end=0; return data")
                .replace("data[end + 4]", "data[copyEnd + 4]"),
            "E104",
        );
        for replacement in [
            "data = make([]byte, 100)",
            "end = 0",
            "data = append(data, 9)",
            "if end > 2 { data = append(data, 9) }",
        ] {
            let test = src.replace("return data", &format!("{replacement}; return data"));
            emit_llvm(&test).unwrap_or_else(|d| panic!("{test}: {d}"));
        }
        emit_llvm(
            &src.replace("end := len(data)", "end := cap(data)")
                .replace("end + 4", "end"),
        )
        .unwrap();
    }
}

#[test]
fn every_unaligned_word_checks_the_correct_prefix_and_preserves_the_owner() {
    let source = include_str!("../../../examples/packets.gown");
    let ir = emit_llvm(source).unwrap();
    for order in ["LittleEndian", "BigEndian"] {
        for bits in [16, 32, 64] {
            let n = bits / 8;
            let short = n - 1;
            let symbol = format!("order.{order}");
            let max = (1u128 << bits) - 1;
            let read = format!("{symbol}.Uint{bits}");
            let put = format!("{symbol}.PutUint{bits}");
            let append = format!("{symbol}.AppendUint{bits}");
            for method in ["", "Put", "Append"] {
                assert!(ir.contains(&format!("@gown.binary.{order}.{method}Uint{bits}(")));
            }
            for call in [
                format!("{read}(data[1:{n}])"),
                format!("{put}(&mut data[1:{n}], 0)"),
            ] {
                let src = program(&call);
                let d = check(&src).unwrap_err();
                assert_eq!("E104", d.code, "{src}: {d}");
                assert!(
                    d.message.contains(&format!("requires {n} bytes"))
                        && d.message.contains(&format!("at most {short}"))
                );
                assert_eq!(d, emit_llvm(&src).unwrap_err());
            }
            reject(
                &program(&format!("p:=data[:]; {put}(&mut data,0); println(p[0])")),
                "E201",
            );
            reject(
                &program(&format!("a:={append}(data,1); println(data[0])")),
                "E204",
            );
            reject(&program(&format!("b:=make([]byte,9); {put}(&mut b[1:],{max}); x:={read}(b[1:]); println(1 / (x - {max}))")),"E107");
            reject(
                &program(&format!(
                    "a:={append}(data,{max}); x:={read}(a[8:]); println(1 / (x - {max}))"
                )),
                "E107",
            );
            reject(
                &program(&format!("a:={append}(data,0); println(a[{}])", 8 + n)),
                "E104",
            );
        }
    }
}

#[test]
fn unsigned_word_diagnostics_preserve_the_high_bit() {
    let body = "order.BigEndian.PutUint64(&mut data, 18446744073709551615); word := order.BigEndian.Uint64(data)";
    emit_llvm(&program(&format!("{body}; println(word)"))).unwrap();
    let src = program(&format!("{body}; println(int(word))"));
    let err = check(&src).unwrap_err();
    assert_eq!(err.code, "E105");
    assert!(err.message.contains("18446744073709551615"));
    assert!(err
        .related
        .iter()
        .any(|(_, s)| s.contains("returns 18446744073709551615")));
    assert_eq!(err, emit_llvm(&src).unwrap_err());
}
