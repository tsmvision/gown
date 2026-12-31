use gownc::{check, check_with, emit_llvm, emit_llvm_with, Options, Profile};

const SRC: &str = include_str!("../../../tests/pass/go-flags.gown");

#[test]
fn flags_use_checked_imports_and_own_their_argument_vector() {
    let ir = emit_llvm(SRC).unwrap();
    let alias = SRC
        .replace("import \"flag\"", "import options \"flag\"")
        .replace("flag.", "options.");
    assert_eq!(ir, emit_llvm(&alias).unwrap());
    assert!(!gownc::is_local_package_path("flag"));
    let moved = include_str!("../../../tests/fail/flag-args-moved.gown");
    let d = check(moved).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E204", 9));
    assert_eq!(emit_llvm(moved).unwrap_err(), d);
}

#[test]
fn declarations_require_allocation_and_type_checked_defaults() {
    let src = r#"package main
import "flag"
func main() {
    set := flag.NewFlagSet("tool", flag.ContinueOnError)
    ip := set.Int("n", 5, "count")
    n, err := ip.Get(set)
}"#;
    let opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(src, opts).unwrap();
    emit_llvm_with(src, opts).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..opts
    };
    let d = check_with(src, core).unwrap_err();
    assert_eq!(d.code, "E302");
    assert_eq!(emit_llvm_with(src, core).unwrap_err(), d);
    let bad = src.replace(", 5,", ", true,");
    let d = check(&bad).unwrap_err();
    assert_eq!(d.code, "E102");
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);
}
