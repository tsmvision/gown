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
