use gownc::{check, check_with, emit_llvm, Options, Profile};

const APP: &str = include_str!("../../../examples/sql.gown");

#[test]
fn query_checks_shared_inputs_and_exclusive_output() {
    let ir = emit_llvm(APP).unwrap();
    assert!(ir.contains("call { %buf, %error } %driver("));
    assert!(ir.contains("call %error @gown.sql.Row.Scan("));
    for (from, to, code) in [
        ("Scan(&mut name)", "Scan(&name)", "E102"),
        ("Scan(&mut name)", "Scan(name)", "E203"),
        ("var name string", "var name int", "E102"),
        ("QueryRowContext(ctx,", "QueryRowContext(db,", "E102"),
        ("query &string", "query string", "E102"),
        ("db &sql.DB", "db &mut sql.DB", "E203"),
        ("sql.OpenTest(lookup)", "sql.OpenTest(UserName)", "E102"),
        (").Scan(&mut name)", ").Scan(", "E002"),
        (").Scan(&mut name)", ").Missing(&mut name)", "E101"),
    ] {
        let changed = APP.replace(from, to);
        let d = check(&changed).expect_err(&changed);
        assert_eq!(d.code, code, "{changed}: {d}");
        assert_eq!(emit_llvm(&changed).unwrap_err(), d);
    }
    for profile in [Profile::Alloc, Profile::Core] {
        let opts = Options {
            profile,
            ..Options::default()
        };
        assert_eq!(check_with(APP, opts).unwrap_err().code, "E302");
    }
}

#[test]
fn row_consumption_and_output_loans_stop_emission() {
    for (source, code, line) in [
        (
            include_str!("../../../tests/fail/sql-moved.gown"),
            "E204",
            7,
        ),
        (include_str!("../../../tests/fail/sql-out.gown"), "E201", 6),
    ] {
        let d = check(source).unwrap_err();
        assert_eq!(d.code, code);
        assert_eq!(d.span.line, line);
        assert!(!d.related.is_empty() && d.help.is_some());
        assert_eq!(emit_llvm(source).unwrap_err(), d);
    }
}
