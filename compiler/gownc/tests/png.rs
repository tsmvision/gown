use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn png_headers_share_config_and_palette_across_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-png.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/png\"", "codec \"image/png\"")
        .replace("image.", "raster.")
        .replace("png.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "png.DecodeConfig",
            "png.parseIHDR",
            "png.verifyChecksum",
            "color.NewPalette",
            "crc32.NewIEEE",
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
fn the_reader_loan_ends_before_the_config_is_used() {
    let src = r#"package main
import ("bytes"; "image/png")
func main() {
    wire := []byte{0}
    r := bytes.NewReader(wire)
    config, err := png.DecodeConfig(&mut r)
    r.Len()
    wire[0] = 9
    p := &config.Palette
    p.Len()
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
fn wrong_png_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/png-mode.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/png-frozen.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/png-alias.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/png-input.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/png-call.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/png-return.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/png-opaque.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/png-private.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/png-kind.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/png-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/png-palette.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/png-loan.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/png-reader.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/png-worker.gown"),
            13,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
