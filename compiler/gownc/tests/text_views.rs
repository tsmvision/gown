use gownc::{check, check_with_packages, emit_llvm, emit_llvm_with_packages, Options, Package};

fn source(body: &str) -> String {
    format!(
        r#"package main
import "strings"
type User struct {{ Name string; Note string }}
func view(s &string) &string {{ return s }}
func forward(s &string) &string {{ return view(s) }}
func name(u &User) &string {{ return u.Name }}
func read(s &string) int {{ return len(s) }}
func take(s string) {{}}
func exclusive(s &mut string) {{ println(s) }}
func main() {{
    text := "aλb"
    u := User{{Name:"abc", Note:"def"}}
    {body}
}}"#
    )
}

fn reject(src: &str, code: &str) {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

#[test]
fn returned_text_has_no_owner_or_cleanup_and_preserves_byte_lengths() {
    let ir = emit_llvm(
        r#"package main
func view(s &string) &string { return s }
func main() { v := view("é"); println(v[1]); println(view("static")) }"#,
    )
    .unwrap();
    assert!(ir.contains("private constant %buf"));
    assert!(ir.contains("call %buf @gown.view("));
    let main = ir.split("define i32 @main()").nth(1).unwrap();
    assert!(!main.contains("call %buf @string.own("));
    assert!(!main.contains("call void @buf.release("));
    for body in [
        "v := forward(text); println(v[3]); text = \"changed\"",
        "v := view(\"ab\"); println(v[1]); println(len(v))",
        "v := name(u); println(v); u.Name = \"new\"",
        "v := view(u.Name); u.Note = \"updated\"; println(v)",
        "println(read(forward(text))); exclusive(&mut text)",
        "saved := strings.Clone(view(text)); take(text); println(saved)",
        "if strings.Contains(view(\"abc\"), view(\"b\")) { println(1) }",
        "var empty string; println(view(empty))",
        "for i := 0; i < 3; i++ { v := forward(text); println(v) }",
    ] {
        emit_llvm(&source(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    for body in [
        "v := view(text); println(v[4])",
        "v := forward(\"λ\"); println(v[2])",
        "v := view(\"\"); println(v[0])",
        "v := view(text); copyText := strings.Clone(v); println(copyText[4])",
    ] {
        reject(&source(body), "E104");
    }
}

#[test]
fn the_loan_covers_the_original_owner_through_the_last_use() {
    for body in [
        "v := forward(text); exclusive(&mut text); println(v)",
        "v := forward(text); take(text); println(v)",
        "v := view(u.Name); u.Name = \"next\"; println(v)",
        "v := name(u); u.Name = \"next\"; println(v)",
        "v := name(u); u = User{}; println(v)",
        "v := forward(text); if true { text = \"other\" }; println(v)",
        "v := forward(text); for i := 0; i < 3; i++ { println(v); text = \"other\" }",
    ] {
        reject(&source(body), "E201");
    }
    for (body, code) in [
        ("v := view(text); take(v)", "E205"),
        ("var own string = view(text)", "E205"),
        ("v := forward(text); v[0] = 1", "E202"),
        ("v := forward(text); exclusive(v)", "E203"),
        ("take(text); v := view(text)", "E204"),
        ("println(cap(view(text)))", "E102"),
        ("for range view(text) {}", "E102"),
        ("v := view(strings.Clone(text))", "E205"),
        ("v := view(\"x\"); exclusive(v)", "E203"),
    ] {
        reject(&source(body), code);
    }
}

#[test]
fn returns_require_one_surviving_origin() {
    for (decl, code) in [
        ("leak(s string) &string { return s }", "E205"),
        ("leak(s, t &string) &string { return s }", "E205"),
        ("leak(s &string) &string { return view(\"abc\") }", "E205"),
        (
            "leak(s &string) &string { v := strings.Clone(s); return view(v) }",
            "E205",
        ),
        ("leak(u User) &string { return u.Name }", "E205"),
        ("leak(s &string) string { return forward(s) }", "E205"),
        ("leak(s &string) &[]byte { return s }", "E103"),
        ("leak(s &[]byte) &string { return s }", "E103"),
        ("leak(s &string) &mut string { return s }", "E205"),
    ] {
        reject(&format!("{}\nfunc {decl}", source("")), code);
    }
    for (file, line, col, code) in [
        (
            include_str!("../../../tests/fail/text-view-loan.gown"),
            8,
            2,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/text-view-local.gown"),
            5,
            2,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/text-view-temporary.gown"),
            7,
            16,
            "E205",
        ),
    ] {
        let d = check(file).unwrap_err();
        assert_eq!((d.span.line, d.span.column, d.code), (line, col, code));
        assert!(d.help.is_some());
        assert_eq!(d, emit_llvm(file).unwrap_err());
    }
}

#[test]
fn forwarding_with_import_aliases_preserves_bounds_and_lifetime() {
    let p = Package {
        path: "example/names",
        source: "package names\nfunc View(s &string) &string { return s }",
    };
    let q = Package {path:"example/read", source:"package read\nimport n \"example/names\"\nfunc Name(s &string) &string { return n.View(s) }"};
    let src = "package main\nimport r \"example/read\"\nfunc main() { s := \"λ\"; v := r.Name(s); println(v[1]) }";
    for pkgs in [[p, q], [q, p]] {
        let opts = Options::default();
        emit_llvm_with_packages(src, opts, &pkgs).unwrap();
        for (change, code) in [
            ("println(v[2])", "E104"),
            ("s = \"bad\"; println(v)", "E201"),
        ] {
            let bad = src.replace("println(v[1])", change);
            let d = check_with_packages(&bad, opts, &pkgs).unwrap_err();
            assert_eq!(d.diagnostic.code, code);
            assert_eq!(d, emit_llvm_with_packages(&bad, opts, &pkgs).unwrap_err());
        }
    }
}
