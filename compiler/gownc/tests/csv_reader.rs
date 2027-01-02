use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn csv_rows_can_leave_a_reader_but_the_readers_source_stays_exclusive() {
    let src = r#"package main
import c "encoding/csv"
type Input struct { Reads int }
func (src &mut Input) Read(dst &mut []byte) (int, error) {
    src.Reads++
    return copy(dst, "A,B\n"), nil
}
func read(src &mut Input) []string {
    r := c.NewReader(src)
    row, err := r.Read()
    return row
}
func main() {
    var src Input
    keep := read(&mut src)
    next := read(&mut src)
    if len(keep) != 2 || len(next) != 2 || src.Reads != 2 { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let e = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %csv.reader @gown.csv.NewReader("));
    assert!(ir.contains("call { %buf, %error } @gown.csv.Reader.Read("));
    assert!(ir.contains("call { %buf, %buf, i64, %error } @gown.csv.readRecord("));
    let invalid = src.replace(
        "row, err := r.Read()",
        "src.Reads = 0; row, err := r.Read()",
    );
    let d = check(&invalid).unwrap_err();
    assert_eq!(d.code, "E201");
    assert_eq!(d, emit_llvm(&invalid).unwrap_err());
}

#[test]
fn csv_settings_inputs_positions_and_ownership_are_checked() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/csvr-alias.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvr-columns.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-drop.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvr-escape.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvr-huge.gown"),
            10,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/csvr-lazy.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-moved.gown"),
            9,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvr-offset.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-origin.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvr-position.gown"),
            9,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/csvr-private.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/csvr-read.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-reborrow.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvr-sentinel.gown"),
            7,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/csvr-shared.gown"),
            10,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvr-source.gown"),
            8,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvr-target.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvr-trim.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvr-unknown.gown"),
            9,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/csvr-value.gown"),
            6,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvr-zero.gown"),
            7,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
