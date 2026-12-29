use gownc::{check_with, emit_llvm_with, Options, Profile, Target};
fn library() -> Options {
    Options {
        library: true,
        ..Options::default()
    }
}
#[test]
fn c_symbols_are_distinct_from_internal_calls() {
    let ir = emit_llvm_with(
        include_str!("../../../tests/platform/bridge.gown"),
        library(),
    )
    .unwrap();
    for s in [
        "define i64 @gown_roundtrip(",
        "call i64 @host_double(",
        "call void @host_record(",
        "call i64 @gown_add(",
        "call i64 @gown.sum(",
    ] {
        assert!(ir.contains(s), "{s}")
    }
    assert!(!ir.contains("@main("))
}
fn reject(s: &str, opts: Options, code: &str) {
    let err = check_with(s, opts).expect_err(s);
    assert_eq!(err.code, code, "{s}: {err}");
    assert_eq!(
        err.to_string(),
        emit_llvm_with(s, opts).unwrap_err().to_string()
    );
}
#[test]
fn c_boundaries_are_scalar_and_explicit() {
    for decl in [
        r#"extern "C" { func test(p &mut bool) }"#,
        r#"extern "C" { func test(p &[]int) }"#,
        r#"extern "C" { func test(p &[2]uint32) }"#,
        r#"export "C" func test(p &string) {}"#,
        r#"export "C" func test(p int) (int, int) { return p, p }"#,
        r#"export "C" func test() bool { return true }"#,
        r#"extern "C" { func free(n int) }"#,
        r#"export "Rust" func test() {}"#,
        r#"export "C" func (n int) test() {}"#,
    ] {
        reject(&format!("package lib\n{decl}"), library(), "E301")
    }
    reject("package main\nfunc main() {}", library(), "E101")
}
#[test]
fn validate_profile_before_emitting_ir() {
    let core = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let ir = emit_llvm_with(include_str!("../../../tests/platform/core.gown"), core).unwrap();
    assert!(ir.contains("thumbv7em-unknown-none-eabi"));
    for sym in ["@printf", "@puts", "@free", "@calloc", "@realloc"] {
        assert!(!ir.contains(sym));
    }
    for src in [
        "func f() { var a []byte }",
        "func f() { a := make([]int, 4) }",
        "func f() { a := []byte{1} }",
        "func f() { println(1) }",
        r#"extern "C" { func host() }"#,
    ] {
        reject(&format!("package app\n{src}"), core, "E302");
    }
    let alloc = Options {
        profile: Profile::Alloc,
        ..library()
    };
    check_with("package app\nfunc f() { a := []int{1} }", alloc).unwrap();
    reject("package app\nfunc f() { println(42) }", alloc, "E302");
    reject(
        "package app\nfunc f() {}",
        Options {
            target: Target::CortexM4,
            ..library()
        },
        "E302",
    );
}

#[test]
fn borrowed_c_arguments_keep_their_access_modes() {
    let app = |body: &str| {
        format!(
            r#"package lib
extern "C" {{
    func read(a, b &int)
    func copy(a &int, b &mut int)
    func store(p &mut int)
}}
func run() {{ n := 1; {body} }}"#
        )
    };
    for body in [
        "read(n, n)",
        "store(&mut n); n++",
        "p := &mut n; store(p); read(p, p)",
    ] {
        check_with(&app(body), library()).unwrap();
    }
    for (body, code) in [
        ("copy(n, &mut n)", "E201"),
        ("p := &n; store(&mut n); read(p, p)", "E201"),
        ("p := &mut n; copy(p, p)", "E201"),
        ("store(n)", "E203"),
        ("p := &n; store(p)", "E203"),
        ("var x uint32; store(&mut x)", "E102"),
        ("a := []byte{1}; store(&mut a[0])", "E102"),
        ("a := []int{1}; store(&mut a[1])", "E104"),
    ] {
        reject(&app(body), library(), code);
    }
    reject(
        r#"package lib
export "C" func bad(p &int) { *p = 1 }"#,
        library(),
        "E202",
    );
}

#[test]
fn both_integer_widths_use_borrowed_addresses() {
    let ir = emit_llvm_with(
        include_str!("../../../tests/platform/bridge.gown"),
        library(),
    )
    .unwrap();
    for fragment in [
        "declare void @host_copy(ptr %a0, ptr %a1)",
        "define i64 @gown_copy(ptr %a0, ptr %a1)",
        "call void @host_copy(ptr %a0, ptr %a1)",
        "load i64, ptr %a0, align 8",
        "define i32 @gown_increment(ptr %a0, ptr %a1)",
        "call void @host_increment(ptr %a0, ptr %a1)",
        "load i32, ptr %a1, align 4",
    ] {
        assert!(ir.contains(fragment), "{fragment}");
    }
}
