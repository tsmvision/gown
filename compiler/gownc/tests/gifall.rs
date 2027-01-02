use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn gif_sequences_include_one_decoder_and_nested_palette_type() {
    let src = include_str!("../../../tests/pass/go-gifall.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/gif\"", "codec \"image/gif\"")
        .replace("image.", "raster.")
        .replace("gif.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "gif.DecodeAll",
            "gif.readImage",
            "gif.uninterlace",
            "image.NewPaletted",
            "gif.config",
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
    g, err := gif.DecodeAll(&mut r)
    r.Len()
    wire[0] = 9
    frames := &g.Image
    count := len(frames)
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
fn wrong_gifall_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/gifall-shared.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/gifall-alias.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifall-call.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifall-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/gifall-frames.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifall-delay.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifall-table.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/gifall-offset.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifall-config.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifall-arg.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/gifall-escape.gown"),
            14,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/gifall-collection.gown"),
            13,
            "E102",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
