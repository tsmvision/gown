use gownc::{check, emit_llvm};

#[test]
fn environment_names_are_shared_and_results_have_one_owner() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/env-access.gown"),
            5,
            "E202",
        ),
        (
            include_str!("../../../tests/fail/env-arity.gown"),
            5,
            "E102",
        ),
        (include_str!("../../../tests/fail/env-byte.gown"), 5, "E105"),
        (
            include_str!("../../../tests/fail/env-lookup.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/env-missing.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/env-moved.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/env-negative.gown"),
            5,
            "E105",
        ),
        (
            include_str!("../../../tests/fail/env-private.gown"),
            5,
            "E101",
        ),
        (include_str!("../../../tests/fail/env-type.gown"), 5, "E102"),
        (include_str!("../../../tests/fail/env-view.gown"), 7, "E201"),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn environment_operates_on_the_host_in_std() {
    use gownc::{check_with, emit_llvm_with, Options, Profile};
    let src = r#"package main
import h "os"
func main() {
    name := "GOWN_NAME+suffix"
    v, ok := h.LookupEnv(name[:9])
    name = ""
    if ok { println(v) }
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.internal.rawEnv("));
    assert_eq!(ir.contains("@GetEnvironmentVariableW("), cfg!(windows));
    assert_eq!(ir.contains("@getenv("), !cfg!(windows));
    for profile in [Profile::Core, Profile::Alloc] {
        let options = Options {
            profile,
            ..Options::default()
        };
        let d = check_with(src, options).unwrap_err();
        assert_eq!(d.code, "E302");
        assert_eq!(emit_llvm_with(src, options).unwrap_err(), d);
    }
}

#[test]
fn os_host_names_are_reserved_on_their_own_platform() {
    let src = r#"package main
import "os"
extern "C" { func SYMBOL(x int) int }
func main() {}"#;
    for symbol in [
        "getenv",
        "strlen",
        "GetEnvironmentVariableW",
        "GetTempPathW",
        "MultiByteToWideChar",
        "WideCharToMultiByte",
    ] {
        let code = src.replace("SYMBOL", symbol);
        check(&code.replace("import \"os\"", "")).unwrap();
        if cfg!(windows) == symbol.starts_with(|c: char| c.is_ascii_uppercase()) {
            let d = check(&code).unwrap_err();
            assert_eq!(d.code, "E301");
            assert_eq!(emit_llvm(&code).unwrap_err(), d);
        } else {
            check(&code).unwrap();
        }
    }
}
