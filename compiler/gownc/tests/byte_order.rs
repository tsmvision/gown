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
