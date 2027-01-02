use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn color_and_palette_share_a_single_color_interface_across_aliases() {
    let src = include_str!("../../../tests/pass/go-color.gown");
    let alias = src
        .replace("\"image/color\"", "ch \"image/color\"")
        .replace("\"image/color/palette\"", "pal \"image/color/palette\"")
        .replace("color.", "ch.")
        .replace("palette.", "pal.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "color.RGBToYCbCr",
            "color.CMYKToRGB",
            "color.NewPalette",
            "palette.Plan9",
            "palette.WebSafe",
        ] {
            let symbol = format!("@gown.{name}(");
            assert_eq!(
                ir.lines()
                    .filter(|line| line.starts_with("define ") && line.contains(&symbol))
                    .count(),
                1,
                "{name}"
            );
        }
    }
}

#[test]
fn palette_owns_its_entries_and_does_not_retain_a_color_borrow() {
    let src = r#"package main
import (
    "image/color"
    "image/color/palette"
)
func main() {
    p := palette.Plan9()
    c := color.Gray{Y: 85}
    p.Set(1, c)
    c.Y = 12
    v, ok := p.At(1)
    p.Set(1, c)
    p.Index(v)
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(
        check_with(
            src,
            Options {
                profile: Profile::Core,
                ..Options::default()
            }
        )
        .unwrap_err()
        .code,
        "E302"
    );
    for path in ["image/color", "image/color/palette"] {
        assert!(!gownc::is_local_package_path(path));
    }
}

#[test]
fn color_conversion_uses_the_public_rgba_method() {
    let src = r#"package main
import "image/color"
type Dot struct { R uint32 }
func (c &Dot) RGBA() (uint32, uint32, uint32, uint32) {
    return c.R, 0, 0, 65535
}
func main() {
    c := Dot{R: 1}
    v := color.RGBA64Model(c)
    c.R = 42
    println(int(v.R))
}"#;
    check(src).unwrap();
    let err = check(&src.replace("&Dot", "&mut Dot")).unwrap_err();
    assert_eq!(err.code, "E102");
}

#[test]
fn wrong_color_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/color-copy.gown"),
            11,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/color-conflict.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/color-readonly.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/color-payload.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-red.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-alpha.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-alpha16.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-method.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/color-models.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-signature.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-receiver.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-access.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/color-private.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/color-arity.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-ycbcr.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-size.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-escape.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/color-worker.gown"),
            11,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/color-typed.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/color-palette.gown"),
            9,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
