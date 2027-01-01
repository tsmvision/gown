use gownc::{check, emit_llvm};

#[test]
fn only_borrowed_writer_at_values_can_back_an_offset_writer() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/offset-empty.gown"),
            5,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/offset-invalid.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/offset-move.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/offset-nested.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/offset-return.gown"),
            3,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/offset-shared.gown"),
            3,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/offset-sink.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/offset-source.gown"),
            9,
            "E201",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn writer_takes_an_exclusive_reference_and_releases_it_at_last_use() {
    use gownc::{check_with, Options, Profile};
    let src = r#"package main
import stream "io"
type Sink struct { Pos int }
func (s &mut Sink) WriteAt(data &[]byte, off int) (int, error) { s.Pos = off; return len(data), nil }
func seek(w &mut stream.OffsetWriter) { w.Seek(1, stream.SeekStart) }
func main() {
    var s Sink
    w := stream.NewOffsetWriter(&mut s, 0)
    seek(&mut w)
    s.Pos = 2
}"#;
    check_with(
        src,
        Options {
            profile: Profile::Alloc,
            ..Options::default()
        },
    )
    .unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.io.OffsetWriter.Seek("));
    assert!(ir.contains("@gown.io.offsetWrite("));
    assert!(!ir.contains("@fopen("));
}

#[test]
fn an_offset_writer_cannot_be_fabricated_or_returned_as_a_zero_value() {
    for body in [
        "func main() { w := io.OffsetWriter{}; w.Seek(1, 0) }",
        "func bad(w io.OffsetWriter) {}\nfunc main() {}",
        "func bad() (w io.OffsetWriter) { return }\nfunc main() {}",
    ] {
        let src = format!("package main\nimport \"io\"\n{body}");
        let err = check(&src).unwrap_err();
        assert_eq!(err.code, "E205", "{err:?}");
        assert_eq!(emit_llvm(&src).unwrap_err(), err);
    }
}
