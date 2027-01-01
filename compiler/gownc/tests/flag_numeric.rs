use gownc::{check, emit_llvm};

#[test]
fn flags_require_exclusive_access_and_preserve_numeric_types() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/flag-num-float.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flag-num-loan.gown"),
            7,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/flag-num-miss.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flag-num-move.gown"),
            8,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/flag-num-read.gown"),
            7,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/flag-num-signed.gown"),
            7,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/flag-num-unsigned.gown"),
            6,
            "E102",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn integer_flags_in_alloc_do_not_pull_in_the_decimal_host() {
    use gownc::{emit_llvm_with, Options, Profile};
    let src = r#"package main
import f "flag"
func Read(args []string) (uint64, error) {
    var options f.FlagSet
    options.Init("test", f.ContinueOnError)
    n := options.Uint64("count", 11, "number of items")
    if err := options.Parse(args); err != nil { return 0, err }
    return n.Get(options)
}
"#;
    let options = Options {
        profile: Profile::Alloc,
        library: true,
        ..Options::default()
    };
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("@gown.strconv.ParseUint("));
    assert!(!ir.contains("readDecimal(") && !ir.contains("@printf("));
    let float = src.replace(
        "n := options.Uint64",
        "options.Float64(\"rate\", 0.5, \"ratio\")\n    n := options.Uint64",
    );
    let err = emit_llvm_with(&float, options).unwrap_err();
    assert_eq!(err.code, "E101");
    assert!(emit_llvm_with(
        &float,
        Options {
            library: true,
            ..Options::default()
        }
    )
    .is_ok());
}
