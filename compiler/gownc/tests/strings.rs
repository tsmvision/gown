use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn strings_move_but_shared_input_survives() {
    for (body, code) in [
        ("t := s; println(s)", "E204"),
        ("t := s; if s == t {}", "E204"),
        ("r := &s; t := s; println(r)", "E201"),
        ("r := &s; s = \"a\"; println(len(r))", "E201"),
        ("s[0]++", "E202"),
        ("r := &mut s[0]", "E102"),
        ("println(cap(s))", "E102"),
        ("println(s[2])", "E104"),
        ("r := &s; t := *r", "E205"),
        ("a, err := os.ReadFile(1)", "E102"),
    ] {
        let src = format!("package main\nimport \"os\"\nfunc main() {{ s := \"ok\"; {body} }}");
        let d = check(&src).expect_err(&src);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&src).unwrap_err(), d);
    }
    let ir = emit_llvm(include_str!("../../../tests/pass/strings.gown")).unwrap();
    assert!(!ir.contains("@fopen"));
    assert!(ir.contains("call %buf @string.own"));
}

#[test]
fn only_std_can_open_host_files() {
    let src = include_str!("../../../examples/read-file.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call { %buf, %error } @gown.os.ReadFile("));
    assert!(ir.contains("call i32 @fclose"));
    let accessor = match std::env::consts::OS {
        "windows" => "_errno",
        "macos" => "__error",
        _ => "__errno_location",
    };
    assert!(ir.contains(&format!("call ptr @{accessor}()")));
    let reserved = r#"package main
extern "C" { func _errno() int }
func main() {}"#;
    assert_eq!(check(reserved).unwrap_err().code, "E301");
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        assert_eq!(check_with(src, opts).unwrap_err().code, "E302");
    }
    let src = "package main\nfunc main() { s := \"abc\" }";
    let mut opts = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    assert_eq!(check_with(src, opts).unwrap_err().code, "E302");
    opts.profile = Profile::Alloc;
    check_with(src, opts).unwrap();
}
