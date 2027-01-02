use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn png_pixels_reuse_the_checked_inflater_across_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-pngdecode.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/png\"", "codec \"image/png\"")
        .replace("image.", "raster.")
        .replace("png.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "png.Decode",
            "png.readImagePass",
            "png.paeth",
            "image.NewNRGBA64",
            "flate.inflate",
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
fn the_reader_loan_ends_before_the_image_is_used() {
    let src = r#"package main
import ("bytes"; "image/png")
func main() {
    wire := []byte{0}
    r := bytes.NewReader(wire)
    img, err := png.Decode(&mut r)
    r.Len()
    wire[0] = 9
    img.At(0, 0)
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
    assert!(!gownc::is_local_package_path("image/png"));
}

#[test]
fn wrong_pngdecode_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/pngdecode-shared.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-view.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-wire.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-arg.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-calls.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-hidden.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-state.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-pixel.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-move.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-target.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-worker.gown"),
            13,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/pngdecode-borrow.gown"),
            14,
            "E203",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
