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
        "package main\nfunc test(f func(string) int) {}\nfunc main() {}",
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

#[test]
fn binary_callbacks_preserve_order_and_integer_widths() {
    let src = include_str!("../../../tests/pass/callback-order.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call i32 %a0(i64 -7, i32 4294967295)"));
    assert!(!ir.contains("@calloc"));
    let core = Options {
        library: true,
        profile: Profile::Core,
        target: Target::CortexM4,
        ..Options::default()
    };
    let src = r#"package device
export "C" func pair(f func(uint32, int64) int64) int64 { return f(4294967295, -3) }"#;
    let ir = emit_llvm_with(src, core).unwrap();
    assert!(ir.contains("call i64 %a0(i32 4294967295, i64 -3)"));
    assert!(!ir.contains("%buf"));
}

#[test]
fn binary_callbacks_reject_wrong_arity_modes_widths_and_escapes() {
    let app = |body: &str| {
        format!("package main\nfunc test(f func(int, uint32) int) {{ {body} }}\nfunc main() {{}}")
    };
    for args in ["", "1", "1, 2, 3", "true, 0", "1, -1", "0, 4294967296"] {
        reject(&app(&format!("f({args})")), "E102");
    }
    reject(&app("go f(1, 2)"), "E207");
    reject(&app("go f(1, false)"), "E102");
    reject(&app("other := f"), "E205");
    let src = include_str!("../../../tests/fail/callback-width.gown");
    for decl in [
        "a, b int",
        "a int",
        "a uint32, b int",
        "a int, b &uint32",
        "a int, b, c uint32",
    ] {
        reject(&src.replace("a, b int", decl), "E102");
    }
    let src = include_str!("../../../tests/fail/callback-forward.gown");
    reject(src, "E102");
    let d = check(src).unwrap_err();
    assert!(d.message.contains("func(int, uint32) int"));
    assert!(d.related[0].1.contains("func(uint32, int) int"));
    assert_eq!((d.span.line, d.related[0].0.line), (6, 5));
}

#[test]
fn events_accept_no_inputs_or_result_and_forward_exact_signatures() {
    let src = include_str!("../../../examples/callback-events.gown");
    let ir = emit_llvm(src).unwrap();
    for spelling in ["call i32 %a0()", "call void %a1(i32", "call void %a2()"] {
        assert!(ir.contains(spelling), "{spelling}");
    }
    assert!(!ir.contains("= call void") && !ir.contains("@calloc"));
    let src = include_str!("../../../tests/platform/events.gown");
    for target in [Target::Host, Target::CortexM4] {
        let ir = emit_llvm_with(
            src,
            Options {
                library: true,
                profile: Profile::Core,
                target,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(ir.contains("call void %a1(i64 -4294967297, i32 %t0)"));
        assert!(!ir.contains("@printf") && !ir.contains("%buf"));
    }
}

#[test]
fn empty_callback_positions_check_results_captures_and_escapes() {
    let failure = include_str!("../../../tests/fail/callback-void.gown");
    reject(failure, "E102");
    let d = check(failure).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (4, 12));
    assert!(d.message.contains("no value") && d.help.unwrap().contains("statement"));
    for (body, code) in [
        ("go done()", "E207"),
        ("go listen(done)", "E207"),
        ("alias := done", "E205"),
        ("done(1)", "E102"),
        ("listen(main)", "E102"),
        ("listen(func() int { return 0 })", "E102"),
        ("listen(func(n int) {})", "E102"),
        ("listen(func() { done() })", "E101"),
    ] {
        reject(&failure.replace("result := done()", body), code);
    }
    let bad = "package main\nfunc listen(f func()) { f() }\nfunc other(f func() uint32) { listen(f) }\nfunc main() {}";
    let d = check(bad).unwrap_err();
    assert!(d.message.contains("func()") && d.related[0].1.contains("func() uint32"));
    reject(bad, "E102");
    for sig in [
        "func(,int)",
        "func(int,)",
        "func() string",
        "func(&bool)",
        "func(int,int,int,int,int,int,int,int,int)",
    ] {
        reject(&failure.replace("func()", sig), "E002");
    }
}

#[test]
fn generic_callbacks_match_the_full_expected_signature() {
    let src = include_str!("../../../examples/generic-callbacks.gown");
    let ir = emit_llvm(src).unwrap();
    for base in ["Add", "Show"] {
        for ty in ["int", "uint32"] {
            let name = format!("@gown.{base}.{ty}");
            assert_eq!(ir.matches(&format!("ptr {name}")).count(), 1);
            assert_eq!(ir.matches(&format!("{name}(")).count(), 1);
        }
        assert!(!ir.contains(&format!("@gown.{base}.bool")));
    }
    let bad = include_str!("../../../tests/fail/generic-callback.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.span.line, d.related[0].0.line), (7, 3));
    assert!(d.message.contains("func(uint32) uint32"));
    assert!(d.related[0].1.contains("allowed types are int"));
    reject(bad, "E102");
    for signature in ["func(int, uint32) int", "func(int, int) uint32"] {
        let bad = format!("package main\nfunc add[T int | uint32](x, y T) T {{ return x + y }}\nfunc use(f {signature}) {{}}\nfunc main() {{ use(add) }}");
        let d = check(&bad).unwrap_err();
        assert_eq!(d.span.line, 4);
        assert!(d.message.contains(signature));
        let help = d.help.as_deref().unwrap();
        assert!(
            help.contains("add[int]") && help.contains("add[uint32]"),
            "{help}"
        );
        reject(&bad, "E102");
    }
    for (from, to) in [
        ("run(Add, Show)", "run(Add, Add)"),
        ("run(Add, Show)", "run(Show, Show)"),
    ] {
        reject(&src.replace(from, to), "E102");
    }
    let app = "package main\nfunc ignore[T any](n T) {}\nfunc call(done func()) { done() }\nfunc main() { call(ignore) }";
    reject(app, "E102");
}

#[test]
fn three_through_eight_inputs_preserve_every_width_and_result() {
    for arity in 3..=8 {
        for mask in 0..1 << arity {
            let words: Vec<_> = (0..arity).map(|i| mask & (1 << i) != 0).collect();
            let types = words
                .iter()
                .map(|w| if *w { "uint32" } else { "int64" })
                .collect::<Vec<_>>()
                .join(", ");
            let args = words
                .iter()
                .map(|w| if *w { "4294967295" } else { "-4294967297" })
                .collect::<Vec<_>>()
                .join(", ");
            let params = words
                .iter()
                .map(|w| {
                    if *w {
                        "i32 4294967295"
                    } else {
                        "i64 -4294967297"
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            for (result, width) in [
                ("", "void"),
                (" int", "i64"),
                (" uint32", "i32"),
                (
                    " bool",
                    if cfg!(all(target_arch = "aarch64", not(target_vendor = "apple"))) {
                        "i1"
                    } else {
                        "zeroext i1"
                    },
                ),
            ] {
                let src = format!("package main\nfunc use(f func({types}){result}) {{ f({args}) }}\nfunc main() {{}}");
                let ir = emit_llvm(&src).unwrap();
                assert!(ir.contains(&format!("call {width} %a0({params})")), "{src}");
                assert!(!ir.contains("= call void") && !ir.contains("@calloc"));
            }
        }
    }
    let src = include_str!("../../../tests/platform/multi.gown");
    for target in [Target::Host, Target::CortexM4] {
        let opts = Options {
            library: true,
            profile: Profile::Core,
            target,
            ..Options::default()
        };
        let ir = emit_llvm_with(src, opts).unwrap();
        assert!(ir.contains("call i64 %a0(i32 4294967295, i64 -4294967297, i32 7, i64 8589934595)"));
        assert!(ir.contains("call void %a1(i64 %t1, i32 4294967295, i64 -8589934593)"));
        assert!(ir.contains("call i64 %a0(i32 4294967295, i64 -4294967297, i32 7, i64 8589934595, i32 2147483648, i64 -8589934593, i32 11, i64 17179869191)"));
        assert!(!ir.contains("%buf"));
    }
}

#[test]
fn wide_callback_errors_point_to_the_argument_or_signature() {
    let bad = include_str!("../../../tests/fail/callback-fourth.gown");
    reject(bad, "E102");
    let d = check(bad).unwrap_err();
    assert_eq!((d.span.line, d.span.column, d.related[0].0.line), (8, 6, 7));
    assert!(d.message.contains("func(int, uint32, int, uint32)"));
    assert!(d.related[0].1.contains("func(int, uint32, int, int)"));
    check(&bad.replace("uint32, int, int)", "uint32, int, uint32)")).unwrap();
    for (expr, code) in [
        ("f(1, 2, 3)", "E102"),
        ("f(1, 2, 3, 4, 5)", "E102"),
        ("f(1, 2, false, 4)", "E102"),
        ("f(1, 2, 3, 4294967296)", "E102"),
        ("go f(1, 2, 3, 4)", "E207"),
    ] {
        let src = format!("package main\nfunc send(f func(int, uint32, int, uint32)) {{ {expr} }}\nfunc main() {{}}");
        reject(&src, code);
    }
    let capture = include_str!("../../../examples/multi-callbacks.gown")
        .replace("sequence(func", "n := 1; sequence(func")
        .replace("10 * c + d", "10 * c + d + n");
    reject(&capture, "E101");

    let src =
        "package main\r\nfunc pass(f func(int, uint32, int, uint32, int, uint32, int, uint32, int)) {}\r\nfunc main() {}";
    reject(src, "E002");
    let d = check(src).unwrap_err();
    assert_eq!(
        (d.span.line, d.span.column),
        (2, src.lines().nth(1).unwrap().rfind("int").unwrap() + 1)
    );
    assert!(d.message.contains("at most 8"));
    let ninth = include_str!("../../../tests/fail/callback-ninth.gown");
    reject(ninth, "E002");
    let err = check(ninth).unwrap_err();
    assert_eq!((err.span.line, err.span.column), (3, 57));
    let eighth = include_str!("../../../tests/fail/callback-eighth.gown");
    reject(eighth, "E102");
    let err = check(eighth).unwrap_err();
    assert_eq!(
        (err.span.line, err.span.column, err.related[0].0.line),
        (8, 6, 7)
    );
    assert!(err
        .message
        .contains("int, uint32, int, uint32, int, uint32, int, uint32"));
    assert!(err.related[0]
        .1
        .contains("int, uint32, int, uint32, int, uint32, int, int"));
    let valid = eighth.replace("int, int))", "int, uint32))");
    check(&valid).unwrap();
    assert!(err
        .help
        .unwrap()
        .contains("input 8 requires 'uint32', found 'int'"));
    for (changed, help) in [
        ("int, uint32, int)", "8 scalar inputs"),
        (
            "int, uint32, int, uint32) bool",
            "expected callback result 'none', found 'bool'",
        ),
    ] {
        let source = eighth.replace("int, uint32, int, int)", changed);
        reject(&source, "E102");
        assert!(check(&source).unwrap_err().help.unwrap().contains(help));
    }
    for bad in ["false", "-1", "4294967296"] {
        reject(&valid.replace("7, 8)", &format!("7, {bad})")), "E102");
    }
    for decl in [
        r#"extern "C" { func run(f func(int, int, int, int, int, int, int, int) bool) }"#,
        r#"export "C" func run(f func(int, int, int, int, int, int, int, int) bool) {}"#,
    ] {
        let src = format!("package main\n{decl}\nfunc main() {{}}");
        emit_llvm(&src).unwrap();
    }
}

#[test]
fn predicates_preserve_the_result_type_in_both_linkage_directions() {
    let src = include_str!("../../../examples/predicates.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("i1 %a1(i64"));
    assert!(ir.contains("i1 %a0(i32 4294967295, i32 4294967295)"));
    assert!(ir.contains("ptr @gown.equal.uint32"));
    let invalid = include_str!("../../../tests/fail/predicate-result.gown");
    reject(invalid, "E102");
    let d = check(invalid).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (7, 7));
    assert!(d.message.contains("func(int) bool"));
    for decl in [
        r#"extern "C" { func apply(f func(int) bool) }"#,
        r#"export "C" func apply(f func() bool) {}"#,
    ] {
        let src = format!("package main\n{decl}\nfunc main() {{}}");
        emit_llvm(&src).unwrap();
    }
    let local = r#"package demo
func accept(f func() bool) bool { return f() }
export "C" func probe() int {
    if accept(func() bool { return true }) { return 42 }
    return 0
}"#;
    let opts = Options {
        library: true,
        profile: Profile::Core,
        target: Target::CortexM4,
        ..Options::default()
    };
    let ir = emit_llvm_with(local, opts).unwrap();
    assert!(ir.contains("call zeroext i1 %a0()") && !ir.contains("@calloc"));
}

#[test]
fn predicate_modes_result_types_and_borrows_are_distinct() {
    let source = |body: &str| {
        format!(
            r#"package main
func use(test func(int) bool) bool {{ return test(1) }}
func borrowed(n &int) bool {{ return *n > 0 }}
func run(status func(int) int, test func(int) bool) {{ {body} }}
func main() {{}}"#
        )
    };
    for (body, code) in [
        ("use(status)", "E102"),
        ("use(borrowed)", "E102"),
        ("use(func(x uint32) bool { return x > 0 })", "E102"),
        ("use(func(x int) int { return x })", "E102"),
        ("n := 1; use(func(x int) bool { return x > n })", "E101"),
        ("var n int = test(1)", "E102"),
        ("saved := test", "E205"),
        ("go use(test)", "E207"),
    ] {
        reject(&source(body), code);
    }
    let d = check(&source("use(status)")).unwrap_err();
    assert!(d.message.contains("func(int) bool") && d.related[0].1.contains("func(int) int"));
}

#[test]
fn forwarded_predicates_locate_every_changed_input_or_result() {
    let mut rejected = 0;
    for n in 0..=8 {
        for mask in 0..1 << n {
            let inputs = (0..n)
                .map(|i| {
                    if mask & (1 << i) == 0 {
                        "int"
                    } else {
                        "uint32"
                    }
                })
                .collect::<Vec<_>>();
            let expected = format!("func({}) bool", inputs.join(", "));
            let mut mismatch = |actual: String, why: String| {
                let source = format!(
                    "package main\nfunc accept(f {expected}) {{}}\nfunc send(f {actual}) {{\n    accept(f)\n}}\nfunc main() {{}}"
                );
                let d = check(&source).expect_err(&source);
                assert_eq!(emit_llvm(&source).unwrap_err(), d);
                assert_eq!(d.code, "E102");
                assert_eq!((d.span.line, d.span.column), (4, 12));
                assert_eq!((d.related[0].0.line, d.related[0].0.column), (3, 11));
                assert!(d.message.contains(&expected), "{source}: {d}");
                assert!(d.related[0].1.contains(&actual), "{source}: {d}");
                assert_eq!(d.help.as_deref(), Some(why.as_str()), "{source}");
                rejected += 1;
            };
            mismatch(
                format!("func({}) int", inputs.join(", ")),
                "expected callback result 'bool', found 'int'".into(),
            );
            for (i, &required) in inputs.iter().enumerate() {
                let mut wrong = inputs.clone();
                wrong[i] = if required == "int" { "uint32" } else { "int" };
                mismatch(
                    format!("func({}) bool", wrong.join(", ")),
                    format!(
                        "callback input {} requires '{required}', found '{}'",
                        i + 1,
                        wrong[i]
                    ),
                );
            }
        }
    }
    assert_eq!(rejected, 4097);
}

#[test]
fn stack_callbacks_preserve_return_widths_and_reject_wrong_tail_arguments() {
    let src = include_str!("../../../tests/platform/multi.gown");
    for target in [Target::Host, Target::CortexM4] {
        let options = Options {
            target,
            library: true,
            profile: Profile::Core,
            ..Options::default()
        };
        let ir = emit_llvm_with(src, options).unwrap();
        for call in [
            "call i32 %a0(i64 -4294967297, i32 4294967295, i32 2147483648, i32 7, i64 8589934595)",
            "call i64 %a0(i32 4294967295, i32 2147483648, i32 9, i64 -4294967297, i64 8589934595, i32 11)",
            "call void %a0(i32 4294967295, i64 -4294967297, i64 8589934595, i32 7, i64 -8589934593, i32 2147483648, i64 17179869191)",
        ] {
            assert!(ir.contains(call), "{call}");
        }
        for (from, to) in [
            ("2147483648, 7, 8589934595", "2147483648, 7, false"),
            ("8589934595, 11)", "8589934595, -1)"),
            ("2147483648, 17179869191)", "2147483648, true)"),
        ] {
            let invalid = src.replace(from, to);
            let d = gownc::check_with(&invalid, options).unwrap_err();
            assert_eq!(d.code, "E102");
            assert_eq!(
                d.span.line,
                src.lines().position(|line| line.contains(from)).unwrap() + 1
            );
            assert_eq!(d, emit_llvm_with(&invalid, options).unwrap_err());
        }
    }
}

#[test]
fn foreign_predicates_require_boolean_results_and_cannot_escape() {
    let valid = r#"package main
extern "C" { func run(p func(uint32, int64) bool) bool }
export "C" func f(test func(uint32, int64) bool) bool {
    return run(test)
}
func main() {}"#;
    let ir = emit_llvm(valid).unwrap();
    assert!(ir.contains("i1 @run(ptr %a0)"));
    assert!(ir.contains("i1 @f(ptr %a0)"));
    for (old, new, code) in [
        (
            "test func(uint32, int64) bool",
            "test func(uint32, int64) int",
            "E102",
        ),
        (
            "test func(uint32, int64) bool",
            "test func(uint32, int64)",
            "E102",
        ),
        (
            "p func(uint32, int64) bool",
            "p func(uint32, int64) uint32",
            "E102",
        ),
        ("return run(test)", "return test(1, true)", "E102"),
        ("return run(test)", "go run(test); return true", "E207"),
        ("return run(test)", "go test(1, 2); return true", "E207"),
    ] {
        reject(&valid.replace(old, new), code);
    }
}

#[test]
fn explicit_callbacks_require_the_requested_instance_and_complete_signature() {
    let sample = include_str!("../../../examples/explicit-callbacks.gown");
    let ir = emit_llvm(sample).unwrap();
    assert!(ir.contains("ptr @gown.add.uint32"));
    assert!(ir.contains("ptr @gown.cmp.Less.int"));
    assert!(!ir.contains("@calloc"));
    let implicit = sample
        .replace("add[uint32]", "add")
        .replace("Less[int64]", "Less");
    assert_eq!(ir, emit_llvm(&implicit).unwrap());
    for (from, to, code) in [
        ("add[uint32]", "add[int]", "E102"),
        ("add[uint32]", "add[bool]", "E102"),
        ("add[uint32]", "combine[uint32]", "E102"),
        ("add[uint32]", "missing[uint32]", "E101"),
        ("add[uint32]", "add[n]", "E102"),
        ("order.Less[int64]", "order.Less[uint32]", "E102"),
        ("order.Less[int64]", "order.Less[bool]", "E102"),
        ("order.Less[int64]", "order.Unknown[int]", "E101"),
        ("order.Less[int64]", "order.Less[string]", "E002"),
        ("order.Less[int64]", "order.Less[int, int]", "E002"),
        ("order.Less[int64]", "order.Compare[int]", "E102"),
        ("println(combine(add[uint32]))", "p := add[uint32]", "E102"),
        (
            "return f(4294967295, 43)",
            "return combine(f[uint32])",
            "E102",
        ),
    ] {
        reject(&sample.replace(from, to), code);
    }
    let bad = include_str!("../../../tests/fail/explicit-callback.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(
        (d.span.line, d.span.column, d.related[0].0.line),
        (8, 10, 3)
    );
    assert!(d.message.contains("order.Less[uint32]"));
    assert_eq!(
        d.help.as_deref(),
        Some("order.Less[uint32] callback input 1 requires 'int', found 'uint32'")
    );
    assert!(d.message.contains("func(int, int) bool"));
    let d = check(&bad.replace("Less[uint32]", "Less[bool]")).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (8, 21));
    assert!(d.message.contains("constraint") && d.message.contains("order.Less"));
}

#[test]
fn generic_callback_arguments_can_forward_a_type_without_capturing_an_index() {
    let src = r#"package main
import order "cmp"
func keep[T any](value T) T { return value }
func run(f func(int) int) int { return f(2) }
func less(f func(int, int) bool) bool { return f(1,2) }
func wrap[Word int](x Word) int {
    a := [2]int{7,8}
    T := 1
    a[T]++
    if less(order.Less[Word]) { return a[T] + run(keep[Word]) }
    return 0
}
func main() { println(wrap(0)) }"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(
        ir,
        emit_llvm(
            &src.replace("Less[Word]", "Less[int]")
                .replace("keep[Word]", "keep[int64]")
        )
        .unwrap()
    );
    emit_llvm(&src.replace("Word", "T")).unwrap();
    for bad in [
        src.replace("Word int]", "Word int | uint32]"),
        src.replace("keep[Word]", "keep[uint32]"),
        src.replace("keep[Word]", "keep[Word+1]"),
        src.replace("keep[Word]", "keep[Other]"),
    ] {
        reject(&bad, "E102");
    }
    let d = check(&src.replace("Word int]", "Word int | uint32]")).unwrap_err();
    assert!(d
        .related
        .iter()
        .any(|(_, msg)| msg.contains("wrap[uint32]")));
}

#[test]
fn generic_functions_accept_fixed_callbacks_on_either_side_of_inference() {
    let sample = include_str!("../../../examples/generic-predicate.gown");
    let ir = emit_llvm(sample).unwrap();
    assert_eq!(ir.matches("call i64 @gown.mark(").count(), 3);
    assert!(ir.contains("call i32 @gown.Choose.uint32(ptr %a0,"));
    assert!(ir.contains("call i64 @gown.Choose.bool(ptr @gown.literal."));
    assert_eq!(
        ir,
        emit_llvm(&sample.replace("Choose(negative,", "Choose[int](negative,")).unwrap()
    );
    assert_eq!(
        ir,
        emit_llvm(&sample.replace("Choose[Word](test,", "Choose(test,")).unwrap()
    );
    let src = r#"package main
func check[T int | uint32](x T) bool { return x != 0 }
func change[T any](slot &mut T, f func(int) bool, next T) {
    if f(1) { *slot = next }
}
func between[T any](f func(), g func(int) bool, x T, h func(int) bool) T {
    f()
    if g(0) && h(1) { return x }
    return x
}
func main() {
    var a [1]uint32
    change(&mut a[0],check[int],42)
    println(between(func() {},check,a[0],check[int64]))
}"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call void @gown.change.uint32(ptr"));
    assert!(ir.contains("call i32 @gown.between.uint32(ptr"));
    reject(&src.replace("check[int],42", "check[uint32],42"), "E102");
    reject(
        &src.replace("func() {},check,a[0]", "func() {},check[uint32],a[0]"),
        "E102",
    );
    reject(&src.replace("check[int64]", "check[uint32]"), "E102");
    reject(&src.replace("g func(int)", "g &func(int)"), "E102");
    reject(
        &src.replace("var a [1]uint32", "var a [1]uint32; r := &a[0]")
            .replace("println(between", "println(*r); println(between"),
        "E201",
    );
    reject(
        &src.replace("func() {}", "func() { println(a[0]) }"),
        "E101",
    );
    reject(
        include_str!("../../../tests/fail/generic-predicate.gown"),
        "E102",
    );
}

#[test]
fn callback_types_follow_the_first_scalar_input_of_the_generic() {
    let sample = include_str!("../../../examples/generic-transform.gown");
    let ir = emit_llvm(sample).unwrap();
    assert!(ir.contains("call i64 @gown.Transform.int(ptr @gown.Twice.int, i64 -7)"));
    assert!(ir.contains("call i32 @gown.Transform.uint32(ptr @gown.Twice.uint32,"));
    assert!(ir.contains("call i64 @gown.WithDefault.bool(ptr @gown.literal."));
    assert!(!ir.contains("@calloc"));
    let explicit = sample
        .replace("Transform(Twice,", "Transform[int](Twice[int64],")
        .replace("Transform(Twice[uint32],", "Transform[uint32](Twice,")
        .replace("Choose(cmp.Less[T],", "Choose[T](cmp.Less,")
        .replace("WithDefault(func", "WithDefault[bool](func");
    assert_eq!(ir, emit_llvm(&explicit).unwrap());
    for (from, to, code) in [
        ("Twice, -7", "Twice[uint32], -7", "E102"),
        ("Twice[uint32], uint32", "Twice[int], uint32", "E102"),
        ("cmp.Less[T]", "cmp.Compare[T]", "E102"),
        ("cmp.Less[T]", "cmp.Less[int]", "E102"),
        (
            "func() bool { return true }",
            "func() int { return 1 }",
            "E102",
        ),
        ("func(T) T", "func(Other) T", "E002"),
        ("func(T) T", "&func(T) T", "E102"),
        ("Twice, -7", "Twice", "E102"),
    ] {
        reject(&sample.replace(from, to), code);
    }
    let bad = include_str!("../../../tests/fail/generic-callback-input.gown");
    reject(bad, "E102");
    let d = check(bad).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (8, 19));
    assert!(d.message.contains("func(bool) bool"));
    assert_eq!(d.related[0].0.line, 7);
    assert!(d
        .help
        .unwrap()
        .contains("input 1 requires 'bool', found 'int'"));
    emit_llvm(&bad.replace("count func(int)", "count func(bool)")).unwrap();
    reject(
        "package main\nfunc noAnchor[T int](f func(int) int) {}\nfunc main() {}",
        "E102",
    );
}

#[test]
fn interleaved_callbacks_preserve_argument_order_and_loan_identity() {
    let src = r#"package main
func twice[T int | uint32](x T) T { return x+x }
func less[T int | uint32](a, b T) bool { return a < b }
func mark(r &mut int, n int) int { *r = 10 * *r + n; return 0 }
func mix[T int | uint32](step int, f func(T) T, u int, g func(T,T) bool, p &mut T, h func(T) T, next T) T {
    if g(*p,next) { *p = h(next) }
    return f(*p)
}
func forward[V int | uint32](f func(V) V, p &mut V, next V) V {
    return mix(1, f, 2, less[V], p, f, next)
}
func main() {
    var n int
    var a [1]uint32
    println(mix(mark(&mut n,1), twice, mark(&mut n,2), less, &mut a[mark(&mut n,3)], twice, 42))
    println(forward(twice, &mut a[0], 7))
}"#;
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.mark(").count(), 3);
    assert_eq!(
        ir,
        emit_llvm(
            &src.replace("mix(mark", "mix[uint32](mark")
                .replace("mix(1", "mix[V](1")
        )
        .unwrap()
    );
    assert!(ir.contains("ptr @gown.less.uint32, ptr"));
    assert!(ir.contains("ptr @gown.twice.uint32"));
    reject(&src.replace("less, &mut a", "less[int], &mut a"), "E102");
    reject(
        &src.replace("println(mix(mark", "r := &a[0]; println(mix(mark")
            .replace("println(forward", "println(*r); println(forward"),
        "E201",
    );
    reject(
        &src.replace("return mix(1, f", "return mix(1, less"),
        "E102",
    );
    reject(
        &src.replace("return mix(1, f", "return mix(1, func(x V) V { return x }"),
        "E101",
    );
}

#[test]
fn boolean_arguments_use_one_calling_convention_for_direct_and_forwarded_calls() {
    let src = include_str!("../../../examples/boolean-callbacks.gown");
    let opts = Options::default();
    let ir = emit_llvm_with(src, opts).unwrap();
    assert!(ir.contains("@gown.flip(i1"));
    assert!(ir.contains("@gown.decide(i1"));
    assert!(ir.contains("call i64 %a1(i1"));
    assert!(ir.contains("call i64 @gown.decide(i1"));
    assert!(ir.contains("zext i1 %a0 to i64"));
    assert!(!ir.contains("@calloc"));
    assert_eq!(
        ir,
        emit_llvm_with(
            &src.replace("apply(flip, true)", "apply[bool](flip, true)"),
            opts
        )
        .unwrap()
    );
    for (from, to, code) in [
        ("send(enabled, tag", "send(1, tag", "E102"),
        ("tag, !enabled, -4294967297", "tag, 1, -4294967297", "E102"),
        ("func flip(enabled bool)", "func flip(enabled int)", "E102"),
        (
            "func(x bool) bool { return x }",
            "func(x int) bool { return true }",
            "E102",
        ),
        (
            "func(bool, uint32, bool, int64)",
            "func(bool, uint32, &bool, int64)",
            "E002",
        ),
        (
            "func(bool, uint32, bool, int64)",
            "func(bool, uint32, bool, int64, bool, bool, bool, bool, bool)",
            "E002",
        ),
    ] {
        reject(&src.replace(from, to), code);
    }
}

#[test]
fn boolean_input_mismatches_identify_the_forwarded_argument_position() {
    let src = "package main\nfunc take(f func(uint32, bool, int)) {}\nfunc pass(g func(uint32, int, int)) { take(g) }\nfunc main() {}";
    reject(src, "E102");
    let d = check(src).unwrap_err();
    assert_eq!(d.span.line, 3);
    assert!(d
        .help
        .unwrap()
        .contains("input 2 requires 'bool', found 'int'"));
}

#[test]
fn callback_errors_show_the_supplied_signature_and_first_difference() {
    let app = |candidate: &str, arg: &str| {
        format!(
        "package main\nfunc run(f func(bool, uint32) int) {{}}\nfunc bad{candidate}\nfunc main() {{ run({arg}) }}"
    )
    };
    for (candidate, found, help) in [
        (
            "(a bool) int { return 0 }",
            "func(bool) int",
            "2 scalar inputs, found 1",
        ),
        (
            "(a int, b int) bool { return false }",
            "func(int, int) bool",
            "input 1 requires 'bool', found 'int'",
        ),
        (
            "(a bool, b &uint32) int { return 0 }",
            "func(bool, &uint32) int",
            "input 2 requires 'uint32', found '&uint32'",
        ),
        (
            "(a &mut bool, b uint32) int { return 0 }",
            "func(&mut bool, uint32) int",
            "input 1 requires 'bool', found '&mut bool'",
        ),
        (
            "(a bool, b uint32) {}",
            "func(bool, uint32)",
            "result 'int', found 'none'",
        ),
        (
            "(a bool, b uint32) (int, bool) { return 0, true }",
            "func(bool, uint32) (int, bool)",
            "result 'int', found '(int, bool)'",
        ),
    ] {
        for arg in ["bad".to_owned(), format!("func{candidate}")] {
            let src = app(candidate, &arg);
            reject(&src, "E102");
            let e = check(&src).unwrap_err();
            assert_eq!((e.span.line, e.span.column), (4, 19));
            assert!(!e.message.contains("literal."));
            assert_eq!(e.related[0].0.line, if arg == "bad" { 3 } else { 4 });
            assert_eq!(e.related[0].1, format!("declared here as {found}"));
            assert!(e.help.as_deref().unwrap().contains(help), "{e:?}");
        }
    }
    let good = "(a bool, b uint32) int { return int(b) }";
    for arg in ["bad".to_owned(), format!("func{good}")] {
        emit_llvm(&app(good, &arg)).unwrap();
    }
}

#[test]
fn infer_scalar_instances_from_callback_inputs_and_results() {
    let src = include_str!("../../../examples/callback-inference.gown");
    let explicit = src
        .replace("Load(func", "Load[int](func")
        .replace("Map(Keep, Word)", "Map[uint32](Keep[uint32], Word)")
        .replace("Map(Flip, Ready)", "Map[bool](Flip, Ready)")
        .replace("Relay(Ready)", "Relay[bool](Ready)")
        .replace("Load(read)", "Load[T](read)")
        .replace("Apply(Keep[uint32])", "Apply[uint32](Keep)");
    assert_eq!(emit_llvm(src).unwrap(), emit_llvm(&explicit).unwrap());
    let consume = "package main\nfunc consume[T any](f func(T)) { var n T; f(n) }\nfunc main() { consume(func(x bool) {}) }";
    assert!(emit_llvm(consume)
        .unwrap()
        .contains("call void @gown.consume.bool("));
    for (from, to, code) in [
        ("Load(read)", "Load(missing)", "E101"),
        ("Load(read)", "Load()", "E102"),
        ("Apply[int](Keep)", "Apply(Keep)", "E102"),
        ("Apply[int](Keep)", "Apply(Ready)", "E102"),
        ("Map(Keep, Word)", "Map(Flip, Word)", "E102"),
        ("Map(Keep, Word)", "Map[bool](Keep, Word)", "E102"),
        ("func Map[T any]", "func Map[T uint32]", "E102"),
        ("func() T", "&func() T", "E102"),
    ] {
        reject(&src.replace(from, to), code);
    }
}

#[test]
fn callback_inference_reports_ambiguity_and_conflicts_at_the_call() {
    let ambiguous = include_str!("../../../tests/fail/callback-ambiguous.gown");
    reject(ambiguous, "E102");
    let d = check(ambiguous).unwrap_err();
    assert_eq!(
        (d.span.line, d.span.column, d.related[0].0.line),
        (11, 10, 3)
    );
    assert!(d.related[0].1.contains("int | uint32 | bool"));
    assert!(d.help.unwrap().contains("apply[int]"));
    check(&ambiguous.replace("apply(keep)", "apply(keep[int])")).unwrap();

    let conflict = include_str!("../../../tests/fail/callback-conflict.gown");
    reject(conflict, "E102");
    let d = check(conflict).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (11, 16));
    assert_eq!((d.related[0].0.line, d.related[1].0.column), (8, 9));
    assert!(d.help.unwrap().contains("requires 'bool', found 'int'"));
    check(&conflict.replace(
        "add(n int) int { return n + 1 }",
        "add(n bool) bool { return !n }",
    ))
    .unwrap();
}

#[test]
fn bundled_callbacks_respect_aliases_visibility_and_signatures() {
    let src = r#"package main
import code "unicode"
func apply(f func(int) int) int { return f(75) }
func main() { println(apply(code.ToLower)) }"#;
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("ptr @gown.unicode.ToLower"));
    let bad = src.replace("code.ToLower", "code.To");
    let d = check(&bad).unwrap_err();
    assert_eq!((d.code, d.span.line, d.related[0].0.line), ("E102", 4, 2));
    assert!(d.message.contains("code.To"));
    assert!(d.related[0]
        .1
        .contains("imported here as func(int, int) int"));
    assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    for name in ["code.caseRange", "code.UpperCase", "code.missing"] {
        let bad = src.replace("code.ToLower", name);
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, "E101");
        assert_eq!(emit_llvm(&bad).unwrap_err(), d);
    }
}
