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

#[test]
fn comparison_reads_string_results_without_copying_or_leaking_them() {
    let src = include_str!("../../../tests/pass/string-results.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call %buf @gown.owned(").count(), 2);
    assert!(ir.contains("call i64 @gown.string.equal("));
    let bad = include_str!("../../../tests/fail/string-result-move.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E204", 7));
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    for (expr, code) in [
        ("text() == 1", "E102"),
        ("text() == number()", "E102"),
        ("number() != text()", "E102"),
        ("view(text()) == \"a\"", "E205"),
    ] {
        let program = format!(
            r#"package main
func text() string {{ return "a" }}
func number() int {{ return 1 }}
func view(s &string) &string {{ return s }}
func main() {{ if {expr} {{}} }}"#
        );
        let d = check(&program).expect_err(expr);
        assert_eq!(d.code, code, "{expr}: {d}");
        assert_eq!(emit_llvm(&program).unwrap_err(), d);
    }
}

#[test]
fn addition_and_ordering_borrow_strings_and_reject_expired_views() {
    let src = include_str!("../../../tests/pass/go-string-ops.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %buf @gown.string.concat("));
    assert!(ir.contains("call i64 @gown.string.compare("));
    assert_eq!(ir.matches("call %buf @gown.once(").count(), 2);
    let src = include_str!("../../../tests/fail/string-append-loan.gown");
    let d = check(src).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E201", 6));
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    for (body, code) in [
        ("s := \"x\"; s += 1", "E102"),
        ("s := \"x\"; s++", "E102"),
        ("s := \"x\"; t := s; s += \"y\"", "E204"),
        ("s := \"x\"; t := s; y := s + t", "E204"),
        ("r := view(\"a\" + \"b\")", "E205"),
        ("s := \"x\"; t := view(s); t += \"!\"", "E102"),
        ("s := \"x\"; t := view(s); *t += \"!\"", "E202"),
        (
            "var m map[string]string; k := \"key\"; m[k] += \"x\"; println(k)",
            "E204",
        ),
    ] {
        let program = format!(
            "package main\nfunc view(s &string) &string {{ return s }}\nfunc main() {{ {body} }}"
        );
        let d = check(&program).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&program).unwrap_err(), d);
    }
}

#[test]
fn splitting_and_joining_keep_independent_text_owners() {
    let src = include_str!("../../../tests/pass/go-split.gown");
    check(src).unwrap();
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("@gown.strings.Join("));
    let moved = include_str!("../../../tests/fail/join-moved.gown");
    let d = check(moved).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E204", 8));
    assert_eq!(emit_llvm(moved).unwrap_err(), d);
}

#[test]
fn case_conversion_borrows_the_input_and_checks_transform_signatures() {
    let app = include_str!("../../../tests/pass/go-case.gown");
    let ir = emit_llvm(app).unwrap();
    for op in ["Map", "ToLower", "ToUpper", "ToTitle"] {
        assert!(ir.contains(&format!("@gown.strings.{op}(")));
    }
    let bad = include_str!("../../../tests/fail/map-case-type.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E102", 8));
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    let moved = r#"package main
import "strings"
func main() { s := "a"; t := s; a := strings.ToLower(s) }"#;
    let d = check(moved).unwrap_err();
    assert_eq!(d.code, "E204");
    assert_eq!(emit_llvm(moved).unwrap_err(), d);
}

#[test]
fn predicate_trims_lend_their_single_input_and_cutset_trims_own() {
    let app = include_str!("../../../tests/pass/go-string-search.gown");
    let ir = emit_llvm(app).unwrap();
    for op in ["TrimFunc", "TrimLeftFunc", "TrimRightFunc"] {
        assert!(ir.contains(&format!("@gown.strings.{op}(")));
        let bad = include_str!("../../../tests/fail/trim-func-loan.gown").replace("TrimFunc", op);
        let d = check(&bad).unwrap_err();
        assert_eq!((d.code, d.span.line), ("E201", 10));
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
        let good = bad.replace(
            "text = \"new\"\n\tprintln(view)",
            "println(view)\n\ttext = \"new\"",
        );
        check(&good).unwrap();
    }
    for op in ["Trim", "TrimLeft", "TrimRight"] {
        let src = format!(
            r#"package main
import "strings"
func main() {{
    text := "XhelloX"
    chars := "X"
    result := strings.{op}(text, chars)
    text = "new"
    chars = "Y"
    println(result)
}}"#
        );
        check(&src).unwrap();
    }
}
