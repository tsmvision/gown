use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn csv_writer_retains_its_sink_and_keeps_each_field_typed() {
    let src = r#"package main
import c "encoding/csv"
type Sink struct { N int }
func (s &mut Sink) Write(data &[]byte) (int, error) {
    s.N += len(data)
    return len(data), nil
}
func main() {
    var dst Sink
    w := c.NewWriter(&mut dst)
    row := []string{"a", "b"}
    w.Comma = 9
    w.UseCRLF = true
    w.Write(row)
    w.Flush()
    if w.Error() != nil || dst.N != 5 { return }
}"#;
    let options = |profile| Options {
        profile,
        ..Options::default()
    };
    check_with(src, options(Profile::Alloc)).unwrap();
    let error = check_with(src, options(Profile::Core)).unwrap_err();
    assert_eq!((error.code, error.span.line), ("E302", 2));
    let ir = emit_llvm(src).unwrap();
    for call in [
        "%csv.writer @gown.csv.NewWriter(",
        "%error @gown.csv.writeRecord(",
        "%error @gown.csv.Writer.Error(",
        "void @gown.csv.Writer.Flush(",
    ] {
        assert!(ir.contains(&format!("call {call}")), "{call}");
    }
    assert!(!gownc::is_local_package_path("encoding/csv"));
    assert!(check(&src.replace("w.Write(row)", "dst.N = 42; w.Write(row)")).is_err());
}

#[test]
fn deferred_csv_flush_precedes_file_cleanup() {
    let src = r#"package main
import ("os"; "encoding/csv")
func main() {
    file, e := os.Create("output")
    if e != nil { return }
    defer file.Close()
    w := csv.NewWriter(&mut file)
    defer w.Flush()
    row := []string{"message"}
    if w.Write(row) != nil { return }
}"#;
    let ir = emit_llvm(src).unwrap();
    // WriteAll also flushes. Check the two cleanup paths of this caller only.
    let main = ir.split_once("define i32 @main() {").unwrap().1;
    let calls = main
        .split_once("\n}")
        .unwrap()
        .0
        .split("call void @gown.csv.Writer.Flush(")
        .skip(1)
        .collect::<Vec<_>>();
    assert_eq!(calls.len(), 2);
    for tail in calls {
        assert!(tail.contains("call %error @gown.os.File.Close("));
    }
}

#[test]
fn reject_invalid_fields_and_sink_access_on_every_entry_point() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/csvw-alias.gown"),
            12,
            "E201",
        ),
        (include_str!("../../../tests/fail/csvw-arg.gown"), 7, "E205"),
        (
            include_str!("../../../tests/fail/csvw-borrow.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-close.gown"),
            12,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/csvw-comma.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvw-crlf.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvw-defer.gown"),
            10,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/csvw-error.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvw-field.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/csvw-late.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-move.gown"),
            10,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvw-private.gown"),
            10,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/csvw-return.gown"),
            7,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvw-shared.gown"),
            11,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/csvw-source.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvw-target.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-type.gown"),
            11,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvw-write.gown"),
            11,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/csvw-zero.gown"),
            8,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/csvw-origin.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-use.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-defer-ref.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/csvw-interface.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/csvw-shadow.gown"),
            11,
            "E201",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
