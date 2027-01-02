use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn jpeg_decoding_shares_one_transform_and_scan_implementation() {
    let src = include_str!("../../../tests/pass/go-jpegdecode.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/jpeg\"", "codec \"image/jpeg\"")
        .replace("image.", "raster.")
        .replace("jpeg.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "jpeg.Decode",
            "jpeg.readBlock",
            "jpeg.idct",
            "jpeg.processSOS",
            "jpeg.refine",
            "jpeg.decodeHuffman",
            "image.NewRGBA64",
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
import ("bytes"; "image/jpeg")
func main() {
    wire := []byte{0}
    r := bytes.NewReader(wire)
    img, err := jpeg.Decode(&mut r)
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
    assert!(!gownc::is_local_package_path("image/jpeg"));
}

#[test]
fn wrong_jpegdecode_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jpegdecode-shared.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-view.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-wire.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-arg.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-calls.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-hidden.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-state.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-pixel.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-move.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-target.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-worker.gown"),
            13,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/jpegdecode-borrow.gown"),
            14,
            "E203",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
