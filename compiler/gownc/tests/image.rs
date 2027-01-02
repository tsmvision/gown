use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn geometry_resolves_named_and_embedded_types_across_import_aliases() {
    let src = include_str!("../../../tests/pass/go-image.gown");
    let alias = src
        .replace("\"image\"", "raster \"image\"")
        .replace("\"image/color\"", "ch \"image/color\"")
        .replace("image.", "raster.")
        .replace("color.", "ch.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "image.NewRGBA",
            "image.NewNRGBA64",
            "image.NewGray16",
            "image.NewCMYK",
            "image.Rect",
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
fn plain_children_are_distinct_fields_in_shared_and_exclusive_reborrows() {
    let source = r#"package main
type P struct { X int }
type Line struct { A P; B P }
func update(line &mut Line) int {
    x := &line.A
    line.B = P{X: 12}
    return x.X
}
func main() {
    var line Line
    update(&mut line)
}"#;
    check_with(
        source,
        Options {
            profile: Profile::Core,
            ..Options::default()
        },
    )
    .unwrap();
    emit_llvm(source).unwrap();
    let overlap = source.replace("line.B =", "line.A =");
    let err = check(&overlap).unwrap_err();
    assert_eq!(err.code, "E201");
    assert!(!err.related.is_empty());
    assert_eq!(err, emit_llvm(&overlap).unwrap_err());
}

#[test]
fn named_fields_have_the_same_size_limit_as_embedded_records() {
    let mut src = String::from("package main\ntype P0 struct { X int }\n");
    for i in 1..=14 {
        let prev = i - 1;
        src.push_str(&format!("type P{i} struct {{ A P{prev}; B P{prev} }}\n"));
    }
    src.push_str("func main() {}\n");
    let err = check(&src).unwrap_err();
    assert_eq!(err.code, "E102");
    assert!(err.message.contains("8192 storage words"));
    assert_eq!(err, emit_llvm(&src).unwrap_err());
}

#[test]
fn image_storage_has_one_owner_and_requires_allocation() {
    let src = r#"package main
import "image"
func main() {
    r := image.Rect(-1, 1, 3, 4)
    p := image.NewRGBA(r)
    v := &p.Pix
    n := len(v)
    q := p
    q.At(n, 1)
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
    assert!(!gownc::is_local_package_path("image"));
    let still_live = src.replace("q.At(n, 1)", "q.At(len(v), 1)");
    assert_eq!(check(&still_live).unwrap_err().code, "E201");
}

#[test]
fn wrong_image_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/image-moved.gown"),
            12,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/image-frozen.gown"),
            13,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/image-alias.gown"),
            13,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/image-exclusive.gown"),
            12,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/image-partial.gown"),
            11,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/image-worker.gown"),
            12,
            "E207",
        ),
        (
            include_str!("../../../tests/fail/image-wrong-value.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-arg.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-point-type.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-nested-type.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-nested-key.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-nested-duplicate.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-private.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-at.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-interface.gown"),
            13,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-set.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-invalid-coordinate.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-wrong-storage.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-bad-color.gown"),
            12,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-wrong-receiver.gown"),
            11,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-field-loan.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/image-field-private.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-promote.gown"),
            13,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/image-recursion.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/image-nested-loan.gown"),
            6,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/image-nested-mutate.gown"),
            6,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/image-nested-escape.gown"),
            6,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
