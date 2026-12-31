use gownc::{check, check_with, emit_llvm, Options, Profile};

const APP: &str = include_str!("../../../examples/http.gown");

fn reject(source: &str, code: &str) {
    let d = check(source).expect_err(source);
    assert_eq!(d.code, code, "{source}: {d}");
    assert_eq!(emit_llvm(source).unwrap_err(), d);
}

#[test]
fn status_codes_use_the_import_binding_and_checked_signature() {
    let src = include_str!("../../../tests/pass/go-http-status.gown");
    check(src).unwrap();
    reject(&src.replacen("web.StatusOK", "http.StatusOK", 1), "E101");
    reject(
        include_str!("../../../tests/fail/http-status-code.gown"),
        "E102",
    );
}

#[test]
fn content_detection_borrows_the_input_and_preserves_profile_boundaries() {
    check(include_str!("../../../tests/pass/go-content-type.gown")).unwrap();
    reject(
        include_str!("../../../tests/fail/content-type-owner.gown"),
        "E204",
    );
    let lookup = r#"package main
import "mime"
func main() {
    ext := ".html"
    kind := mime.TypeByExtension(ext)
}"#;
    let alloc = Options {
        profile: Profile::Alloc,
        ..Default::default()
    };
    check_with(lookup, alloc).unwrap();
    gownc::emit_llvm_with(lookup, alloc).unwrap();
    reject(&lookup.replace("(ext)", "(2)"), "E102");
}

#[test]
fn file_mounts_keep_only_static_strings_and_load_file_support_on_demand() {
    let src = include_str!("../../../tests/pass/go-file-server.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @gown.http.ServeMux.Handle("));
    assert!(ir.contains("@gown.http.files.serveFile("));
    assert!(!ir.contains("@socket("));
    assert!(!emit_llvm(APP).unwrap().contains("@gown.os.Open("));
    reject(
        include_str!("../../../tests/fail/file-handler-borrow.gown"),
        "E102",
    );
    reject(&src.replace("web.Dir(", "bad.Dir("), "E102");
    reject(&src.replace("web.FileServer(", "web.NewServer("), "E102");
    reject(&src.replace("\"/tmpfiles/\"", "\"/tmpfiles\""), "E102");
    reject(&src.replace("\"/wrong/\"", "123"), "E102");
}

#[test]
fn redirect_checks_status_and_borrowed_arguments() {
    let src = include_str!("../../../tests/fail/http-redirect-status.gown");
    reject(src, "E105");
    reject(&src.replace("600", "99"), "E105");
    reject(&src.replace("600", "true"), "E102");
    check(&src.replace("600", "http.StatusFound")).unwrap();
    let valid = include_str!("../../../tests/pass/go-http-redirect.gown");
    let ir = emit_llvm(valid).unwrap();
    assert!(ir.contains("call void @gown.http.Redirect("));
    assert!(!ir.contains("@socket("));
}

#[test]
fn callbacks_check_signatures_bodies_and_ownership() {
    let ir = emit_llvm(APP).unwrap();
    assert!(ir.contains("call void %handler("));
    assert!(!ir.contains("@socket("));
    check(&APP.replace('\n', "\r\n")).unwrap();
    for (from, to, code) in [
        ("w &mut http.", "w &http.", "E102"),
        ("r &mut http.", "r http.", "E205"),
        ("mux &mut", "mux &", "E203"),
        ("w.Header()", "x := *w; w.Header()", "E205"),
        ("w.Header()", "println(len(outer)); w.Header()", "E101"),
        (
            "Register(&mut mux)",
            "moved := mux; Register(&mut mux)",
            "E204",
        ),
        ("Content-Type", "Other", "E102"),
        ("w.Header()", "w.WriteHeader(600); w.Header()", "E105"),
        (
            "w.Header()",
            "code := 99; w.WriteHeader(code); w.Header()",
            "E105",
        ),
        ("w.Header()", "w.Header(", "E002"),
        ("w.Header()", "w.Header().", "E002"),
    ] {
        reject(&APP.replace(from, to), code);
    }
    reject(include_str!("../../../tests/fail/http-header.gown"), "E201");
    for profile in [Profile::Core, Profile::Alloc] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        assert_eq!(check_with(APP, opts).unwrap_err().code, "E302");
    }
}

#[test]
fn routes_have_one_optional_parameter_and_static_storage() {
    for pattern in [
        "GET",
        "get /",
        "GET users",
        "GET /a{b}",
        "GET /{}",
        "GET /{x}/{y}",
        "GET /{a",
        "GET /a}",
        "GET /a?b",
        "GET /{a b}",
    ] {
        reject(&APP.replace("GET /users/{id}", pattern), "E102");
    }
    let app = APP.replace("mux.HandleFunc(", "p := \"GET /\"; mux.HandleFunc(");
    reject(&app.replace("\"GET /users/{id}\"", "p"), "E102");
    let captured = APP
        .replace("mux.HandleFunc(", "saved := \"value\"; mux.HandleFunc(")
        .replace("r.PathValue(\"id\")", "saved");
    let e = check(&captured).unwrap_err();
    assert!(e.help.unwrap().contains("capture"));
    for (pos, _) in APP.char_indices() {
        let prefix = &APP[..pos];
        assert_eq!(check(prefix), emit_llvm(prefix).map(|_| ()));
    }
}
