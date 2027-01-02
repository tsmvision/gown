use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn ycbcr_uses_the_shared_color_conversion_with_aliased_imports() {
    let src = include_str!("../../../tests/pass/go-ycbcr.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("image.", "raster.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "image.NewYCbCr",
            "image.NewNYCbCrA",
            "image.newPlanes",
            "color.RGBA64Model",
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
fn separate_planes_can_be_borrowed_together() {
    let src = r#"package main
import "image"
func fill(y, cb, cr &mut []byte) {
    y[0] = 41
    cb[0] = 42
    cr[0] = 43
}
func main() {
    p := image.NewYCbCr(image.Rect(1, 1, 9, 9), image.YCbCrSubsampleRatio420)
    fill(&mut p.Y, &mut p.Cb, &mut p.Cr)
    next := p
    next.At(1, 1)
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
    for (bad, code) in [
        (src.replace("p.Cr", "p.Cb"), "E201"),
        (src.replace("next.At", "p.At"), "E204"),
        (
            src.replace("next := p", "go func() { p.At(1, 1) }()\n    next := p"),
            "E303",
        ),
    ] {
        let err = check(&bad).unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err, emit_llvm(&bad).unwrap_err());
    }
}

#[test]
fn wrong_ycbcr_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/ycbcr-luma.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-chroma.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-alpha.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-base.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-moving.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-moved.gown"),
            16,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-frozen.gown"),
            16,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-worker.gown"),
            16,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-ratio.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-kind.gown"),
            16,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-pixel.gown"),
            17,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-position.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-bounds.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-private.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-draw.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-leaf.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/ycbcr-clip.gown"),
            15,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
