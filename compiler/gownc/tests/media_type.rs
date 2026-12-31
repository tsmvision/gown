use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn parsed_parameters_are_owned_and_lookups_preserve_the_map_loan() {
    let src = include_str!("../../../tests/pass/go-mime.gown");
    let ir = emit_llvm(src).unwrap();
    for name in ["ParseMediaType", "FormatMediaType", "combine", "decodePart"] {
        assert!(ir.contains(&format!("@gown.mime.{name}(")));
    }
    let bad = include_str!("../../../tests/fail/mime-loan.gown");
    let e = check(bad).unwrap_err();
    assert_eq!((e.code, e.span.line), ("E201", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), e);
    let alias = "package main\nimport media \"mime\"\nfunc main() { typ, params, err := media.ParseMediaType(\"text/plain\"); result := media.FormatMediaType(typ, params) }";
    check_with(
        alias,
        Options {
            profile: Profile::Alloc,
            ..Default::default()
        },
    )
    .unwrap();
    let core = Options {
        profile: Profile::Core,
        ..Default::default()
    };
    assert_eq!(check_with(alias, core).unwrap_err().code, "E302");
}
