use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn draws_share_image_and_color_declarations_across_import_aliases() {
    let src = include_str!("../../../tests/pass/go-draw.gown");
    let alias = src
        .replace("\"image/draw\"", "compositor \"image/draw\"")
        .replace("draw.", "compositor.")
        .replace("\"image/color\"", "pixel \"image/color\"")
        .replace("color.", "pixel.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "draw.Draw",
            "draw.DrawMask",
            "draw.DrawWithin",
            "draw.distribute",
            "image.NewPaletted",
            "image.NewUniform",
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
fn a_qualified_file_field_uses_the_resolved_package() {
    let src = r#"package main
import z "archive/zip"
type Catalog struct { Zip z.File }
func main() {
    var v Catalog
    var f z.File
    v.Zip = f
}"#;
    emit_llvm(src).unwrap();
    let src = "package main\nimport files \"os\"\ntype Job struct { Input files.File `json:\"stream\"` }\nfunc main() {}";
    let err = check(src).unwrap_err();
    assert_eq!(err.code, "E102");
    assert_eq!(err, emit_llvm(src).unwrap_err());
    let missing = src.replace("\"os\"", "\"encoding/json\"");
    assert_eq!(check(&missing).unwrap_err().code, "E101");
}

#[test]
fn imported_records_are_checked_in_ordinary_fields_and_rejected_in_c_layouts() {
    let src = r#"package main
import c "image/color"
type Pixel struct { Value c.RGBA64 }
func main() { var p Pixel; p.Value = c.RGBA64{R: 45} }"#;
    emit_llvm(src).unwrap();
    let repr = src.replace("type Pixel", "@repr(C)\ntype Pixel");
    let err = check(&repr).unwrap_err();
    assert_eq!(err.code, "E301");
    assert_eq!(err, emit_llvm(&repr).unwrap_err());
}

#[test]
fn compositing_works_in_alloc() {
    let src = r#"package main
import ("image"; "image/draw")
func main() {
    r := image.Rect(-1, 1, 3, 4)
    p := image.NewRGBA(r)
    u := image.White()
    draw.Draw(&mut p, r, u, r.Min, draw.Src)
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
    assert!(!gownc::is_local_package_path("image/draw"));
}

#[test]
fn wrong_draw_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/draw-moved.gown"),
            15,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/draw-frozen.gown"),
            15,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/draw-pixels.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-table.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-index.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-index-dst.gown"),
            14,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-overlap.gown"),
            14,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-mask.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-alias.gown"),
            16,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-src.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-mode.gown"),
            15,
            "E203",
        ),
        (include_str!("../../../tests/fail/draw-op.gown"), 15, "E102"),
        (
            include_str!("../../../tests/fail/draw-dst.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-worker.gown"),
            15,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/draw-within.gown"),
            15,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/draw-position.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-signature.gown"),
            15,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-uniform.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/draw-opaque.gown"),
            14,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/draw-private.gown"),
            15,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/draw-hidden.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/draw-qualifier.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/draw-interface.gown"),
            10,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/draw-child-move.gown"),
            16,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/draw-color-field.gown"),
            15,
            "E201",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
