use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn png_output_resolves_through_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-pngencode.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/png\"", "codec \"image/png\"")
        .replace("image.", "raster.")
        .replace("png.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "png.Encode",
            "png.writeChunk",
            "png.filterRow",
            "png.EncodePaletted",
            "png.paeth",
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
import ("bytes"; "image"; "image/png")
func main() {
    var dst bytes.Buffer
    src := image.NewNRGBA64(image.Rect(0, 0, 1, 3))
    err := png.EncodeNRGBA64(&mut dst, src)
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
fn wrong_pngencode_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/pngencode-mode.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/pngencode-dst.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-view.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pngencode-source.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/pngencode-palette.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-raw.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-alias.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pngencode-level.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-calls.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngencode-hidden.gown"),
            13,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/pngencode-worker.gown"),
            14,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
