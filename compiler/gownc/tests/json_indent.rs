use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn marshal_indent_links_a_single_internal_buffer_without_exporting_its_import() {
    let src = r#"package main
import j "encoding/json"

type Note struct {
	Text string
	ID int
}

func main() {
	n := Note{Text: "<a>", ID: 1}
	data, err := j.MarshalIndent(n, ">", "--")
	if err != nil || len(data) == 0 { return }
	again, problem := j.MarshalIndent(n, "", "\t")
	if problem != nil || !j.Valid(again) { return }
}"#;
    let alloc = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(src, alloc).unwrap();
    let inaccessible = src.replace("func main() {", "func main() { var b bytes.Buffer;");
    assert_eq!(check(&inaccessible).unwrap_err().code, "E101");
    for program in [
        src.to_owned(),
        src.replace("import j", "import buffer \"bytes\"\nimport j"),
        src.replace("type Note", "import buffer \"bytes\"\ntype Note"),
    ] {
        let ir = emit_llvm(&program).unwrap();
        for symbol in [
            "bytes.bufferText",
            "json.MarshalIndent.record0",
            "json.indentEncoded",
            "utf8.DecodeLastRune",
        ] {
            let defined = ir
                .lines()
                .filter(|line| {
                    line.starts_with("define ") && line.contains(&format!("@gown.{symbol}("))
                })
                .count();
            assert_eq!(defined, 1, "{symbol}");
        }
        assert!(!ir.contains("@gown.json.bytes."));
    }
}

#[test]
fn both_marshal_forms_share_values_and_keep_independent_signatures() {
    let src = r#"package main
import j "encoding/json"
func main() {
    data := []int{2, 3}
    prefix := ">"
    indent := "--"
    a, first := j.Marshal(data)
    b, second := j.MarshalIndent(data, prefix, indent)
    data[1] = 4
    prefix = ""
    indent = ""
    if len(a) == len(b) { println("spacing") }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call { %buf, %error } @gown.json.Marshal.ints("));
    assert!(ir.contains("call { %buf, %error } @gown.json.MarshalIndent.ints("));
}

#[test]
fn reject_aliased_buffers_and_invalid_format_arguments() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/jfmt-alias.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jfmt-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jfmt-borrow.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jfmt-indent.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jfmt-input.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/jfmt-moved.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/jfmt-prefix.gown"),
            9,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jfmt-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/jfmt-resource.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jfmt-shared.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/jfmt-slice.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/jfmt-type.gown"),
            9,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert!(error.standard.is_none());
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}
