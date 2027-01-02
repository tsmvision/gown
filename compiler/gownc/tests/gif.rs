use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn gif_pixels_reuse_the_checked_inflater_across_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-gif.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/gif\"", "codec \"image/gif\"")
        .replace("image.", "raster.")
        .replace("gif.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "gif.Decode",
            "gif.readImage",
            "gif.uninterlace",
            "image.NewPaletted",
            "gif.DecodeConfig",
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
import ("bytes"; "image/gif")
func main() {
    wire := []byte{0}
    r := bytes.NewReader(wire)
    img, err := gif.Decode(&mut r)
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
    assert!(!gownc::is_local_package_path("image/gif"));
}

#[test]
fn wrong_gif_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/gif-shared.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gif-config.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gif-wire.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gif-guard.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gif-alias.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gif-hidden.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gif-internal.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/gif-result.gown"),
            12,
            "E102",
        ),
        (include_str!("../../../tests/fail/gif-arg.gown"), 12, "E102"),
        (
            include_str!("../../../tests/fail/gif-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/gif-pixels.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gif-table.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gif-worker.gown"),
            13,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/gif-image.gown"),
            14,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
