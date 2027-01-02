use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn jpeg_writing_shares_transforms_across_aliases() {
    let src = include_str!("../../../tests/pass/go-jpegencode.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/jpeg\"", "codec \"image/jpeg\"")
        .replace("image.", "raster.")
        .replace("jpeg.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "jpeg.Encode",
            "jpeg.EncodeGray",
            "jpeg.EncodeYCbCr",
            "jpeg.writeBlock",
            "jpeg.fdct",
            "jpeg.dctBox",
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
import ("bytes"; "image"; "image/jpeg")
func main() {
    var dst bytes.Buffer
    src := image.NewNRGBA64(image.Rect(0, 0, 1, 3))
    err := jpeg.Encode(&mut dst, src, jpeg.Options{})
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
fn wrong_jpegencode_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jpegencode-mode.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-input.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-opts.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-kind.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-planes.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-view.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-pix.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-move.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-alias.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-hidden.gown"),
            13,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-arg.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-worker.gown"),
            14,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/jpegencode-field.gown"),
            13,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
