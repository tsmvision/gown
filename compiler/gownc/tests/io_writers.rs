use gownc::{check, emit_llvm};

#[test]
fn io_methods_require_exclusive_writers_byte_values_and_complete_method_sets() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/stream-write-close.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/stream-write-foreign.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/stream-write-low.gown"),
            3,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/stream-write-mode.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/stream-write-moved.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/stream-write-range.gown"),
            3,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/stream-write-shared.gown"),
            3,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn indirect_byte_writes_check_the_int_before_dispatch() {
    let ir = emit_llvm(
        r#"package main
import "io"
func put(dst &mut io.ByteWriter, n int) error { return dst.WriteByte(n) }
func main() {}"#,
    )
    .unwrap();
    let body = ir.split("@gown.put(").nth(1).unwrap();
    assert!(
        body.find("call void @buf.check(i1 %byteok").unwrap() < body.find("%iface.method").unwrap()
    );
    assert!(ir.contains("define internal void @buf.check("));
}

#[test]
fn only_matching_concrete_methods_take_the_text_path() {
    let src = r#"package main
import "io"
type Sink struct { N int }
func (s &mut Sink) Write(data &[]byte) (int,error) { return len(data),nil }
func (s &mut Sink) WriteString(data &string) (int,error) { return len(data),nil }
func main() { var sink Sink; io.WriteString(&mut sink, "λ") }
"#;
    for (src, direct) in [
        (src.to_owned(), true),
        (src.replace("data &string", "data string"), false),
    ] {
        let ir = emit_llvm(&src).unwrap();
        let main = ir.split("define i32 @main()").nth(1).unwrap();
        assert_eq!(
            main.contains("call { i64, %error } @gown.io.WriteString("),
            !direct
        );
        assert_eq!(main.contains("call { i64, %error } @gown.method."), direct);
    }
}
