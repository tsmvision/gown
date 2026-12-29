use gownc::{check, emit_llvm, emit_llvm_with, Options, Profile, Target};

fn reject(source: &str, code: &str) {
    let e = check(source).expect_err(source);
    assert_eq!(e.code, code, "{source}: {e}");
    assert_eq!(emit_llvm(source).unwrap_err(), e);
}

#[test]
fn callbacks_are_typed_code_pointers() {
    let ir = emit_llvm(include_str!("../../../examples/callbacks.gown")).unwrap();
    assert!(ir.contains("call i64 %a1(i64"));
    assert!(ir.contains("ptr @gown.increment"));
    assert!(!ir.contains("@calloc"));
    let opts = Options {
        library: true,
        ..Options::default()
    };
    let host =
        emit_llvm_with(include_str!("../../../tests/platform/callbacks.gown"), opts).unwrap();
    for spelling in [
        "ptr @host_inc",
        "ptr @doubled",
        "ptr @gown.literal.0",
        "ptr @gown.square",
        "call i64 %a1(i32",
        "call i32 %a1(i64",
    ] {
        assert!(host.contains(spelling), "{spelling}");
    }
    let thumb = emit_llvm_with(
        include_str!("../../../tests/platform/callback.gown"),
        Options {
            profile: Profile::Core,
            target: Target::CortexM4,
            ..opts
        },
    )
    .unwrap();
    assert!(thumb.contains("define i64 @update(ptr %a0, ptr %a1) nounwind"));
    assert!(thumb.contains("call i64 %a1(i64"));
    assert!(!thumb.contains("@calloc"));
}

#[test]
fn signature_and_capture_mistakes_fail_before_codegen() {
    let source = |arg: &str| {
        format!(
            r#"package main
func apply(f func(int) int) int {{ return f(1) }}
func wrong(x &int) int {{ return *x }}
func main() {{ n := 1; apply({arg}) }}"#
        )
    };
    check(&source("func(x int64) int { return x }")).unwrap();
    for arg in [
        "wrong",
        "n",
        "nil",
        "func(x int) uint32 { return 1 }",
        "func(x uint32) int { return 3 }",
        "func(x, y int) int { return x }",
    ] {
        reject(&source(arg), "E102");
    }
    reject(&source("func(x int) int { return x + n }"), "E101");
    reject(&source("missing"), "E101");
    reject(
        "package main\nfunc test(f &func(int) int) {}\nfunc main() {}",
        "E102",
    );
    reject(
        "package main\nfunc test(f func(bool) int) {}\nfunc main() {}",
        "E002",
    );
}

#[test]
fn forwarding_only_lasts_for_the_current_call() {
    let source = |body: &str| {
        format!(
            r#"package main
func invoke(f func(int) int) {{ f(4) }}
func other(f func(uint32) int) {{}}
func test(f func(int) int) {{ {body} }}
func main() {{}}"#
        )
    };
    check(&source("invoke(f); f(f(4))")).unwrap();
    for (body, code) in [
        ("go f(1)", "E207"),
        ("go invoke(f)", "E207"),
        ("copy := f", "E205"),
        ("r := &f", "E205"),
        ("f = f", "E205"),
        ("other(f)", "E102"),
        ("f()", "E102"),
        ("f(1, 2)", "E102"),
        ("f(true)", "E102"),
        ("go f(true)", "E102"),
    ] {
        reject(&source(body), code);
    }
    let d = check(include_str!("../../../tests/fail/callback-escape.gown")).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (4, 2));
    assert!(d.message.contains("callback 'f'"));
    assert!(d.help.unwrap().contains("remove 'go'"));
}
