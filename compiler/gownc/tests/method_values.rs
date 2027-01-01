use gownc::{check, emit_llvm, format_files};

const DEMO: &str = include_str!("../../../tests/pass/method-value.gown");

fn reject(src: &str, code: &str) -> gownc::Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{d}");
    assert_eq!(d, emit_llvm(src).unwrap_err());
    d
}

#[test]
fn keep_the_receiver_loan_through_forwarded_callbacks_and_projection() {
    let ir = emit_llvm(DEMO).unwrap();
    assert!(ir.contains("%iface.from"));
    assert!(ir.contains("call i64 @gown.bound."));
    assert!(!ir.contains("@gown.method.interface."));
    let formatted = format_files(&[DEMO]).unwrap();
    check(&formatted[0]).unwrap();
    let retained = include_str!("../../../tests/fail/method-retained.gown");
    let d = reject(retained, "E201");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (9, 8, 10)
    );
    reject(
        &DEMO.replace(
            "println(relay(add, 1))",
            "c.N++\n    println(relay(add, 1))",
        ),
        "E201",
    );
    reject(&DEMO.replace("relay(add, 1)", "relay(read, 1)"), "E102");
    let mode = include_str!("../../../tests/fail/method-projection.gown");
    let d = reject(mode, "E102");
    assert!(d.message.contains("receiver permission"));
    assert!(d.help.unwrap().contains("&mut"));
    reject(
        include_str!("../../../tests/fail/method-escape.gown"),
        "E205",
    );
    reject(&DEMO.replace("println(read())", "g := read"), "E205");
}

#[test]
fn method_instantiation_is_fixed_at_the_binding_and_cannot_change_permissions() {
    let src = "package main
type Box struct { N int }
func (b &Box) Pick[T int | uint32](x T) T { return x }
func relay(f func(int) int) int { return f(42) }
func main() { var b Box; pick := b.Pick[int]; println(relay(pick)); b.N++ }";
    emit_llvm(src).unwrap();
    for bad in ["b.Pick", "b.Pick[bool]", "b.Pick[uint32]"] {
        reject(&src.replace("b.Pick[int]", bad), "E102");
    }
    reject(
        &DEMO.replace("add := c.Add", "r := &c; add := r.Add"),
        "E203",
    );
}

#[test]
fn by_value_binding_takes_the_owned_receiver_at_the_binding() {
    let src = "package main
type Packet struct { Data []byte }
func (p Packet) Size() int { return len(p.Data) }
func main() { p := Packet{Data: []byte{42}}; size := p.Size; println(size()) }";
    emit_llvm(src).unwrap();
    reject(
        &src.replace("println(size())", "println(len(p.Data))"),
        "E204",
    );
    reject(
        &src.replace("println(size())", "println(size()); println(size())"),
        "E204",
    );
}
