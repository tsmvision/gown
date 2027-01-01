use gownc::{check, check_with, emit_llvm, Options, Profile};

fn program(body: &str) -> String {
    format!(
        r#"package main
import t "strings"
func relay(s &string) &string {{ return t.TrimSpace(s) }}
func main() {{
    text := " 　λ 猫 \n"
    {body}
}}"#
    )
}

fn reject(src: &str, code: &str) {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

#[test]
fn trim_is_a_borrow_even_for_empty_or_unchanged_text() {
    for body in [
        "v := relay(text); text = \"changed\"; println(v)",
        "v := t.TrimSpace(text); moved := text; println(len(v))",
        "text = \"\"; v := t.TrimSpace(text); text = \"x\"; println(v)",
        "text = \"same\"; v := t.TrimSpace(text); text = \"x\"; println(v)",
        "v := t.TrimSpace(text[1:]); text = \"x\"; println(v)",
    ] {
        reject(&program(body), "E201");
    }
    for (body, code) in [
        ("v := t.TrimSpace(text); v[0] = 0", "E202"),
        ("var v string = t.TrimSpace(text)", "E205"),
        ("v := t.TrimSpace(t.Clone(text))", "E205"),
        ("v := t.TrimSpace(1)", "E102"),
        ("v := t.TrimSpace()", "E102"),
        ("n := t.spaceWidth(0,0,0)", "E101"),
    ] {
        reject(&program(body), code);
    }
    let src = program("v := t.TrimSpace(text); saved := t.Clone(v); text = \"new\"");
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
    let d = check(include_str!("../../../tests/fail/trim-space-loan.gown")).unwrap_err();
    assert_eq!(
        (d.span.line, d.span.column, d.related[0].0.line),
        (8, 10, 7)
    );
}

#[test]
fn result_bounds_use_the_selected_interval_and_its_utf8_start() {
    for body in [
        "v := t.TrimSpace(text); println(v[5]); text = \"new\"",
        "v := t.TrimSpace(text[:6]); println(v[1])",
        "v := t.TrimSpace(t.TrimSpace(text)); println(v[3:6])",
        "v := t.TrimSpace(\"\u{200b}x\u{200b}\"); println(v[6])",
        "v := t.TrimSpace(\"\u{180e}x\u{180e}\"); println(v[0])",
        "println(t.TrimSpace(\"\"))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    for body in [
        "v := t.TrimSpace(text); println(v[6])",
        "v := t.TrimSpace(text[:6]); println(v[2])",
        "v := t.TrimSpace(text); println(v[1:])",
        "v := t.TrimSpace(t.TrimSpace(text)); println(v[4:])",
        "v := t.TrimSpace(\" \\t　\"); println(v[0])",
        "var s string; v := t.TrimSpace(s); println(v[0])",
        "v := t.TrimSpace(\"\u{180e}x\u{180e}\"); println(v[1])",
        "v := t.TrimSpace(text); c := t.Clone(v); println(c[6])",
    ] {
        reject(&program(body), "E104");
    }
    reject(
        include_str!("../../../tests/fail/trim-space-end.gown"),
        "E104",
    );
}

#[test]
fn imported_body_returns_a_descriptor_without_copying_the_input() {
    let ir = emit_llvm(include_str!("../../../examples/trim-space.gown")).unwrap();
    let body = ir
        .split_once("define internal %buf @gown.strings.TrimSpace(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    assert!(body.contains("call %buf @string.slice"));
    assert!(
        !body.contains("@string.own") && !body.contains("@buf.make") && !body.contains("@buf.drop")
    );
}

#[test]
fn trim_bytes_accepts_binary_data_without_turning_it_into_text() {
    let src = include_str!("../../../examples/trim-bytes.gown");
    let ir = emit_llvm(src).unwrap();
    let body = ir
        .split_once("define internal %buf @gown.bytes.TrimSpace(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    assert!(body.contains("call %buf @buf.slice"));
    assert!(
        !body.contains("@string.") && !body.contains("@buf.make") && !body.contains("@buf.drop")
    );
    let src = |body: &str| {
        format!(
            r#"package main
import b "bytes"
func relay(data &[]byte) &[]byte {{ return b.TrimSpace(data) }}
func main() {{ data := []byte{{0,32,255,32,0}}; {body} }}"#
        )
    };
    for body in [
        "v := b.TrimSpace(data[1:4]); n := len(v); data[2] = 0",
        "v := b.TrimSpace(data); copy := b.Clone(v); data = append(data, 20)",
        "v := relay(data); n := cap(v); moved := data",
        "var empty []byte; n := len(b.TrimSpace(empty))",
    ] {
        check_with(
            &src(body),
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            },
        )
        .unwrap();
    }
    for (body, code) in [
        (
            "v := relay(data); data = append(data,1); println(v[0])",
            "E201",
        ),
        (
            "v := b.TrimSpace(data[1:4]); data[2] = 1; println(len(v))",
            "E201",
        ),
        ("v := b.TrimSpace(data); c := data; println(cap(v))", "E201"),
        ("v := b.TrimSpace(data); v[0] = 1", "E202"),
        ("var c []byte = b.TrimSpace(data)", "E205"),
        ("v := b.TrimSpace(\"a\")", "E102"),
        ("var ints []int; v := b.TrimSpace(ints)", "E102"),
    ] {
        reject(&src(body), code);
    }
    let loan = check(include_str!("../../../tests/fail/trim-bytes-loan.gown")).unwrap_err();
    assert_eq!(
        (loan.code, loan.span.line, loan.related[0].0.line),
        ("E201", 9, 8)
    );
    reject(
        include_str!("../../../tests/fail/trim-bytes-write.gown"),
        "E202",
    );
}
