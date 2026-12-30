use gownc::{check, check_with, emit_llvm, Options, Profile};

fn program(body: &str) -> String {
    format!(
        r#"package main
import (b "bytes"; t "strings")
func next() int {{ return 255 }}
func test(n int) {{
    data := []byte{{0, 255, 0}}
    text := "λxλ"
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
fn both_directions_borrow_the_source_and_validate_once_before_searching() {
    for input in [
        "b.IndexByte(data",
        "b.LastIndexByte(data[:]",
        "t.IndexByte(text",
        "t.LastIndexByte(text[2:]",
    ] {
        for arg in ["0", "255", "n", "data[1]", "text[0]"] {
            let src = program(&format!(
                "pos := {input}, {arg}); data[0] = 7; text = \"new\""
            ));
            check_with(
                &src,
                Options {
                    profile: Profile::Alloc,
                    ..Options::default()
                },
            )
            .unwrap();
            assert_eq!(
                check_with(
                    &src,
                    Options {
                        profile: Profile::Core,
                        ..Options::default()
                    }
                )
                .unwrap_err()
                .code,
                "E302"
            );
        }
        let ir = emit_llvm(&program(&format!("pos := {input}, next())"))).unwrap();
        let body = ir
            .split_once("define internal void @gown.test(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(body.matches("call i64 @gown.next()").count(), 1);
        assert_eq!(body.matches("call void @buf.check(i1 %byteok").count(), 1);
        assert!(body.find("call i64 @gown.next()").unwrap() < body.find("%byteok").unwrap());
        assert!(body.find("%byteok").unwrap() < body.rfind("call i64 @gown.").unwrap());
    }
}

#[test]
fn invalid_needles_point_at_the_second_argument() {
    for input in [
        "b.IndexByte(data",
        "b.LastIndexByte(data[:0]",
        "t.IndexByte(text",
        "t.LastIndexByte(\"\"",
    ] {
        for value in [
            "-1",
            "256",
            "data[1]+1",
            "text[0]+50",
            "9223372036854775807",
        ] {
            let statement = format!("pos := {input}, {value})");
            let src = program(&statement);
            reject(&src, "E105");
            let d = check(&src).unwrap_err();
            assert_eq!(
                (d.span.line, d.span.column),
                (7, 5 + statement.rfind(value).unwrap())
            );
            assert!(d.help.unwrap().contains("255"));
        }
        reject(&program(&format!("pos := {input}, true)")), "E102");
        reject(&program(&format!("pos := {input}, uint32(10))")), "E102");
    }
    for (file, line, col) in [
        (
            include_str!("../../../tests/fail/index-byte-high.gown"),
            7,
            32,
        ),
        (
            include_str!("../../../tests/fail/index-byte-low.gown"),
            6,
            36,
        ),
    ] {
        let d = check(file).unwrap_err();
        assert_eq!((d.code, d.span.line, d.span.column), ("E105", line, col));
        assert_eq!(emit_llvm(file).unwrap_err(), d);
    }
}

#[test]
fn views_obey_aliasing_and_only_the_bundled_symbols_check_byte_arguments() {
    for (body, code) in [
        ("p := &mut data[1:]; b.IndexByte(data,1); p[0]=0", "E201"),
        (
            "p := &mut text; t.LastIndexByte(text,32); println(p)",
            "E201",
        ),
        ("b.IndexByte(text, 1)", "E102"),
        ("t.IndexByte(data, 1)", "E102"),
        ("m := data; b.LastIndexByte(data,1)", "E204"),
        ("m := text; t.LastIndexByte(text,1)", "E204"),
        ("b.IndexByte(data)", "E102"),
    ] {
        reject(&program(body), code);
    }
    let local = "package main\nfunc IndexByte(x int) int { return x }\nfunc main() { println(IndexByte(300)) }";
    assert!(!emit_llvm(local).unwrap().contains("%byteok"));
}
