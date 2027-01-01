use gownc::{check, emit_llvm};

#[test]
fn default_log_checks_prefix_lifetime_output_and_native_name_collisions() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/deflog-flags.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflog-hidden.gown"),
            6,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/deflog-output.gown"),
            5,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflog-prefix.gown"),
            6,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/deflog-store.gown"),
            7,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/deflog-write.gown"),
            4,
            "E301",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn published_prefix_is_always_static_and_uses_no_mutable_string_owner() {
    let src = include_str!("../../../tests/pass/go-default-log.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("load atomic ptr, ptr @log.defaultPrefix"));
    assert!(ir.contains("store atomic ptr %data, ptr @log.defaultPrefix"));
    for line in ir
        .lines()
        .filter(|l| l.contains("call void @gown.log.SetPrefix("))
    {
        assert!(line.contains("ptr @.literal") && line.contains(".buf)"));
    }
    assert!(ir.contains(if cfg!(windows) {
        "@_write(i32 2,"
    } else {
        "@write(i32 2,"
    }));
}

#[test]
fn unrelated_packages_can_still_declare_a_c_write_symbol() {
    let src = include_str!("../../../tests/fail/deflog-write.gown");
    let plain = src
        .replace("import \"log\"", "")
        .replace("log.Print(1)", "");
    check(&plain).unwrap();
}
