use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn gif_output_resolves_through_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-gifencode.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/gif\"", "codec \"image/gif\"")
        .replace("image.", "raster.")
        .replace("gif.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "gif.Encode",
            "gif.EncodeAll",
            "gif.writeBlocks",
            "gif.EncodePaletted",
            "image.NewPaletted",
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
fn writes_do_not_retain_the_image_or_the_destination() {
    let src = r#"package main
import ("bytes"; "image"; "image/gif")
func main() {
    var dst bytes.Buffer
    src := image.NewNRGBA64(image.Rect(0, 0, 1, 3))
    err := gif.Encode(&mut dst, src, gif.Options{})
    dst.Len()
    p := src
    p.At(0, 1)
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
}

#[test]
fn wrong_gifencode_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/gifencode-mode.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gifencode-input.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-opts.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-kind.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-view.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifencode-palette.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-frames.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-loan.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifencode-move.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/gifencode-alias.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifencode-hidden.gown"),
            13,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gifencode-arg.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifencode-worker.gown"),
            14,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
