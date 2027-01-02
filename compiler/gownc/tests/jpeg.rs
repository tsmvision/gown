use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn jpeg_headers_resolve_through_renamed_imports() {
    let src = include_str!("../../../tests/pass/go-jpeg.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/jpeg\"", "codec \"image/jpeg\"")
        .replace("image.", "raster.")
        .replace("jpeg.", "codec.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "jpeg.DecodeConfig",
            "jpeg.processSOF",
            "jpeg.metadata",
            "jpeg.nextMarker",
            "jpeg.isRGB",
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
import ("bytes"; "image/jpeg")
func main() {
    wire := []byte{0}
    r := bytes.NewReader(wire)
    config, err := jpeg.DecodeConfig(&mut r)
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
    assert!(!gownc::is_local_package_path("image/jpeg"));
}

#[test]
fn wrong_jpeg_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jpeg-shared.gown"),
            12,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/jpeg-alias.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpeg-arg.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpeg-input.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpeg-call.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpeg-moved.gown"),
            14,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jpeg-view.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpeg-field.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jpeg-model.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jpeg-worker.gown"),
            13,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/jpeg-internal.gown"),
            12,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jpeg-hidden.gown"),
            12,
            "E101",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
