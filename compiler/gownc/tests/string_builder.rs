use gownc::{check, emit_llvm};

#[test]
fn builders_reject_bad_sizes_moves_and_odd_replacement_lists() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/builder-byte.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/builder-grow.gown"),
            6,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/builder-limit.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/builder-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/builder-moved.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/builder-private.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/builder-size.gown"),
            8,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/builder-utf8.gown"),
            7,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/replacer-arity.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/replacer-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/replacer-spread.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/replacer-writer.gown"),
            7,
            "E203",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn bundled_records_share_a_namespace_with_the_reader_across_a_diamond() {
    use gownc::{emit_llvm_with_packages, Options, Package};
    let src = r#"package main
import ("factory"; t "strings")
func main() {
    b := factory.Make()
    r := t.NewReplacer("ab", "c")
    s := b.String()
    val := r.Replace(s)
    reader := t.NewReader(val)
    println(reader.Len())
}"#;
    let source = r#"package factory
import "strings"
func Make() strings.Builder {
    var b strings.Builder
    b.WriteString("ab")
    return b
}"#;
    let ir = emit_llvm_with_packages(
        src,
        Options::default(),
        &[Package {
            path: "factory",
            source,
        }],
    )
    .unwrap();
    assert_eq!(
        ir.lines()
            .filter(
                |line| line.starts_with("define ") && line.contains("@gown.strings.NewReplacer(")
            )
            .count(),
        1
    );
    emit_llvm(include_str!("../../../tests/pass/go-builder.gown")).unwrap();
}

#[test]
fn private_checks_cannot_be_forged_and_do_not_affect_user_methods() {
    let src = r#"package main
import "strings"
type Builder struct { limit int }
func (b &mut Builder) Grow(n int) { b.limit = n }
func (b &mut Builder) WriteByte(n int) { b.limit = n }
func main() {
    var b Builder
    b.Grow(-4)
    b.WriteByte(300)
    var other strings.Builder
    other.Grow(12)
    other.WriteByte(195)
    other.WriteByte(169)
    println(other.String())
}"#;
    emit_llvm(src).unwrap();
    for method in ["checkString(true)", "builderText(p)"] {
        let src = format!(
            "package main\nimport \"strings\"\nfunc main() {{ var p []byte; strings.{method} }}"
        );
        let err = check(&src).unwrap_err();
        assert_eq!(err.code, "E101");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
