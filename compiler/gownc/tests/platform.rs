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
fn c_boundaries_require_supported_explicit_signatures() {
    for decl in [
        r#"extern "C" { func test(p &mut bool) }"#,
        r#"extern "C" { func test(p &[]int) }"#,
        r#"extern "C" { func test(p [2]uint32) }"#,
        r#"extern "C" { func test(p &[0]uint32) }"#,
        r#"export "C" func test(p &mut [0]int) {}"#,
        r#"export "C" func test() [2]int { return [2]int{} }"#,
        r#"export "C" func test(p &string) {}"#,
        r#"export "C" func test(p int) (int, int) { return p, p }"#,
        r#"export "C" func test(x &bool) bool { return *x }"#,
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

#[test]
fn only_explicit_integer_layouts_cross_by_reference() {
    let src = include_str!("../../../tests/platform/layout.gown");
    let ir = emit_llvm_with(src, library()).unwrap();
    assert!(ir.contains("%record.0 = type { i64, i64 }"));
    assert!(ir.contains("getelementptr %record.0, ptr %a0, i32 0, i32 1"));
    check_with(&src.replace("@repr(C)\n", "@repr(C) "), library()).unwrap();
    for (from, to) in [
        ("@repr(C)", ""),
        ("@repr(C)", "@repr(Rust)"),
        ("first, second int64", ""),
        ("first, second int64", "first, second string"),
        ("pair &Pair", "pair Pair"),
        ("pair &mut Pair", "pair Pair"),
        (
            "func gown_sum(pair &Pair) int",
            "func gown_sum(pair &Pair) Pair",
        ),
    ] {
        reject(&src.replace(from, to), library(), "E301");
    }
    let private = include_str!("../../../tests/fail/abi-private.gown");
    let err = check_with(private, Options::default()).unwrap_err();
    assert_eq!(err.span.line, 8);
    assert!(err.help.unwrap().contains("@repr(C)"));
    reject(private, Options::default(), "E301");
}

#[test]
fn layout_annotations_preserve_nominal_types_and_field_borrows() {
    let app = |body: &str| {
        format!(
            r#"package lib
@repr(C) type Pair struct {{ x, y int }}
@repr(C) type Other struct {{ x, y int }}
extern "C" {{ func update(p &mut Pair, delta &int) }}
func run() {{ var p Pair; {body} }}"#
        )
    };
    check_with(&app("n := p.x; update(&mut p, n)"), library()).unwrap();
    reject(&app("update(&mut p, p.y)"), library(), "E201");
    reject(&app("var q Other; update(&mut q, p.x)"), library(), "E102");
    reject(
        &app("q := &p.y; n := 3; update(&mut p, n); n = *q"),
        library(),
        "E201",
    );
}

#[test]
fn transfer_callbacks_need_no_host_services_and_cannot_escape() {
    let options = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let src = include_str!("../../../tests/platform/device.gown");
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("define i32 @transfer(i32 %a0, ptr %a1, ptr %a2, ptr %a3) nounwind"));
    assert!(ir.contains("call i32 %a1(i32 0)"));
    assert!(ir.contains("call i32 %a1(i32 4)"));
    assert!(ir.contains("call i32 %a2(i32 %t"));
    for line in ir.lines().filter(|line| line.starts_with("declare ")) {
        assert!(
            line.contains("@llvm."),
            "unexpected runtime dependency: {line}"
        );
    }
    for (from, to, code) in [
        ("count &mut", "count &", "E202"),
        ("*count = 0", "go read(0)", "E207"),
        ("*count = 0", "println(limit)", "E302"),
        ("*count = 0", "var data []byte", "E302"),
        ("status := read(0)", "status := read(4294967296)", "E102"),
    ] {
        reject(&src.replace(from, to), options, code);
    }
}

#[test]
fn mixed_layout_preserves_member_widths_and_weakest_legal_alignment() {
    let src = include_str!("../../../tests/platform/mixed.gown");
    let ir = emit_llvm_with(src, library()).unwrap();
    for fragment in [
        "%record.0 = type { i32, i64, i32 }",
        "%record.1 = type { i32, i32, i32 }",
        "load %record.1, ptr %a1, align 4",
        "store %record.1 %t0, ptr %a0, align 4",
        "getelementptr %record.0, ptr %a0, i32 0, i32 2",
        "icmp ugt i32",
    ] {
        assert!(ir.contains(fragment), "{fragment}");
    }
    let core = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let device = r#"package device
@repr(C) type Status struct { flag uint32; count int64; data uint32 }
export "C" func read(p &Status) uint32 { return p.data }"#;
    let ir = emit_llvm_with(device, core).unwrap();
    assert!(ir.contains("%record.0 = type { i32, i64, i32 }"));
    assert!(!ir.contains("%buf"));
    reject(&device.replace("@repr(C)", ""), core, "E301");
    reject(&device.replace("flag uint32", "flag string"), core, "E301");
}

#[test]
fn mixed_fields_reject_aliases_overflow_and_implicit_width_changes() {
    let opts = Options::default();
    let alias = include_str!("../../../tests/fail/abi-field-loan.gown");
    let d = check_with(alias, opts).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (13, 2));
    assert_eq!((d.related[0].0.line, d.related[1].0.line), (12, 14));
    reject(alias, opts, "E201");
    let bad = include_str!("../../../tests/fail/abi-width.gown");
    for expr in ["p.Value", "4294967296", "-1"] {
        reject(
            &bad.replace("= p.Value", &format!("= {expr}")),
            opts,
            "E102",
        );
    }
    let src = include_str!("../../../examples/mixed-fields.gown");
    reject(&src.replace("4294967295", "4294967296"), opts, "E102");
    check_with(&src.replace("@repr(C)", ""), opts).unwrap();
    let json = r#"package main
import "encoding/json"
type Payload struct { number uint32 }
func main() { var b []byte; var p Payload; json.Unmarshal(b, &mut p) }"#;
    check_with(json, opts).unwrap();
    let ir = emit_llvm_with(json, opts).unwrap();
    assert!(ir.contains("call { i32, i64, %error } @gown.json.word("));
}

#[test]
fn synthetic_event_state_needs_disjoint_exclusive_outputs() {
    let options = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let src = include_str!("../../../tests/platform/device.gown");
    let ir = emit_llvm_with(src, options).unwrap();
    assert!(ir.contains("define void @record_irq(i32 %a0, ptr %a1, ptr %a2) nounwind"));
    let caller =
        "\nfunc deliver() { var n uint32; var sum uint32; record_irq(1, &mut n, &mut sum) }";
    let program = format!("{src}{caller}");
    check_with(&program, options).unwrap();
    for (from, to, code) in [
        ("&mut n, &mut sum", "&mut n, &mut n", "E201"),
        ("&mut n, &mut sum", "n, &mut sum", "E203"),
        ("digest &mut uint32", "digest &uint32", "E202"),
        ("*handled++", "println(event)", "E302"),
        ("*handled++", "var buf []byte", "E302"),
        ("record_irq(1,", "go record_irq(1,", "E207"),
    ] {
        reject(&program.replace(from, to), options, code);
    }
}

#[test]
fn foreign_fixed_arrays_preserve_length_mutability_and_alignment() {
    let src = include_str!("../../../tests/platform/arrays.gown");
    for target in [Target::Host, Target::CortexM4] {
        let opts = Options {
            target,
            profile: Profile::Core,
            ..library()
        };
        let ir = emit_llvm_with(src, opts).unwrap();
        assert!(ir.contains("define i32 @copy_words(ptr %a0, ptr %a1)"));
        assert!(ir.contains("load [3 x i32], ptr %a0, align 4"));
        assert!(ir.contains("store [3 x i32]") && ir.contains(", ptr %a1, align 4"));
        assert!(ir.contains("icmp ult i64") && ir.contains("@llvm.trap()"));
        assert!(!ir.contains("@calloc") && !ir.contains("@free"));
        reject(&src.replace("*dst = *src", "*src = *dst"), opts, "E202");
        reject(&src.replace("dst[1]++", "dst[Width]++"), opts, "E104");
        for op in ["guarded_and", "guarded_or"] {
            assert!(ir.contains(&format!("define i64 @{op}(ptr %a0, i64 %a1)")));
        }
        reject(&src.replace("values[index]++", "values[2]++"), opts, "E104");
        reject(&src.replace("index >= 0 &&", "index &&"), opts, "E102");
        reject(&src.replace("index < 0 ||", "index ||"), opts, "E102");
    }
    let call = include_str!("../../../tests/platform/import-arrays.gown");
    check_with(call, library()).unwrap();
    for (from, to, code) in [
        ("dst &mut [3]uint32", "dst &mut [2]uint32", "E102"),
        ("dst &mut [3]uint32", "dst &mut [3]int", "E102"),
        (
            "host_arrays(src, &mut dst)",
            "host_arrays(src, dst)",
            "E203",
        ),
        (
            "host_arrays(src, &mut dst)",
            "host_arrays(src, &dst)",
            "E102",
        ),
    ] {
        reject(&call.replace(from, to), library(), code);
    }
    let alias = include_str!("../../../tests/fail/abi-array-alias.gown");
    let d = check_with(alias, Options::default()).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (10, 9, 11)
    );
    reject(alias, Options::default(), "E201");
    check_with(
        &alias.replace(
            "write(&mut values)\n\tprintln(*view)",
            "println(*view)\n\twrite(&mut values)",
        ),
        Options::default(),
    )
    .unwrap();
    let combined = r#"package lib
extern "C" { func edit(a &[2]int, b &mut [2]int) }
func call() { var x [2]int; edit(x, &mut x) }"#;
    reject(combined, library(), "E201");
}

#[test]
fn core_records_allow_typed_callbacks_and_reject_foreign_imports() {
    let opts = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let src = include_str!("../../../tests/platform/core_records.gown");
    let ir = emit_llvm_with(src, opts).unwrap();
    assert!(ir.contains("define i64 @alter_packet(ptr %a0, ptr %a1) nounwind"));
    assert!(ir.contains("call i64 %a1(i64 "));
    assert!(ir.contains("load %record.1, ptr %a1, align 4"));
    reject(
        include_str!("../../../tests/platform/mixed.gown"),
        opts,
        "E302",
    );
    reject(
        &src.replace("func(int64, uint32)", "func(uint32, int64)"),
        opts,
        "E102",
    );
    reject(&src.replace("p &mut Packet", "p &Packet"), opts, "E202");
    reject(&src.replace("*dst = *src", "*src = *dst"), opts, "E202");
    reject(
        &format!("{src}\nfunc overlap() {{ var w Words; copy_record(&mut w, w) }}"),
        opts,
        "E201",
    );
}

#[test]
fn generic_pairs_stay_internal_to_scalar_c_exports() {
    let src = include_str!("../../../tests/platform/generics.gown");
    let core = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let ir = emit_llvm_with(src, core).unwrap();
    for signature in [
        "define i32 @replace_word(ptr %a0, i32 %a1, i32 %a2)",
        "define i64 @replace_signed(ptr %a0, i32 %a1, i64 %a2)",
        "define internal { i32, i64 } @gown.replace.uint32",
        "define internal { i64, i64 } @gown.replace.int",
    ] {
        assert!(ir.contains(signature), "{signature}");
    }
    for (from, to, code) in [
        ("func replace[T", "export \"C\" func replace[T", "E102"),
        ("enabled uint32", "enabled &bool", "E301"),
        ("next uint32) uint32", "next uint32) (uint32, bool)", "E301"),
        ("dst &mut uint32", "dst &uint32", "E203"),
        ("dst &mut T", "dst &T", "E202"),
    ] {
        reject(&src.replace(from, to), core, code);
    }
}

#[test]
fn boolean_scalars_use_c_widths_at_the_call_boundary() {
    let host = include_str!("../../../tests/platform/bridge.gown");
    let ir = emit_llvm_with(host, library()).unwrap();
    for fragment in [
        "i1 @host_select(i1",
        "i1 @gown_flag(i1",
        "i1 @host_negative(i64",
        "zext i1 %a0 to i64",
        "ptr @host_negative",
        "i1 %a0(i64",
        "i1 @gown_nonzero(i32",
        "ret i1 ",
        " = zext i1 %flag",
    ] {
        assert!(ir.contains(fragment), "{fragment}");
    }
    let thumb = Options {
        target: Target::CortexM4,
        profile: Profile::Core,
        ..library()
    };
    let ir = emit_llvm_with(
        include_str!("../../../tests/platform/predicates.gown"),
        thumb,
    )
    .unwrap();
    assert!(ir.contains("define zeroext i1 @choose_flag(i1 zeroext %a0, i32 %a1, i64 %a2)"));
    assert!(ir.contains("call zeroext i1 @gown.accepts("));
    assert!(ir.contains("call zeroext i1 %a0("));
    assert!(ir.contains("define i32 @flag_value(i1 zeroext %a0, i32 %a1, i64 %a2, i1 zeroext %a3)"));
    assert!(ir.contains("call i32 %a0(i1 zeroext "));
    assert!(ir.contains("define i32 @wide_flag_value(i1 zeroext %a0, i1 zeroext %a1, i64 %a2, i1 zeroext %a3, i32 %a4, i1 zeroext %a5, i64 %a6, i32 %a7)"));
    let mixed = include_str!("../../../tests/platform/predicates.gown");
    for (from, to) in [
        ("f(first, tag,", "f(1, tag,"),
        ("-4294967297, second)", "-4294967297, tag)"),
        ("f(first, second,", "f(tag, second,"),
        ("f(first, second,", "f(first, tag,"),
        ("tag < 2147483648, tag,", "tag, tag,"),
        ("tag % 2 == 1, 8589934595", "tag, 8589934595"),
    ] {
        reject(&mixed.replace(from, to), thumb, "E102");
    }
    for (from, to, code) in [
        ("host_select(enabled,", "host_select(42,", "E102"),
        ("negative bool", "negative &bool", "E301"),
        ("enabled bool", "enabled &mut bool", "E301"),
        ("value int) bool", "value int) (bool, bool)", "E301"),
        ("return value != 0", "return value", "E103"),
    ] {
        reject(&host.replace(from, to), library(), code);
    }
}

#[test]
fn consumed_growth_uses_one_allocator_and_releases_before_trapping() {
    let src = include_str!("../../../tests/platform/allocator_boundary.gown");
    let external = Options {
        external_allocator: true,
        ..library()
    };
    let ir = emit_llvm_with(src, external).unwrap();
    for symbol in ["@gown_alloc_zeroed(", "@gown_resize(", "@gown_release("] {
        assert!(ir.contains(symbol));
    }
    for symbol in ["@calloc(", "@realloc(", "@free("] {
        assert!(!ir.contains(symbol));
    }
    let growth = ir
        .split_once("define internal %buf @buf.append(")
        .unwrap()
        .1;
    let failure = growth
        .split_once("failed:")
        .unwrap()
        .1
        .split_once("write:")
        .unwrap()
        .0;
    assert_eq!(failure.matches("call void @buf.drop(%buf %old)").count(), 1);
    assert!(failure.find("@buf.drop").unwrap() < failure.find("@llvm.trap").unwrap());
    reject(
        src,
        Options {
            profile: Profile::Core,
            ..library()
        },
        "E302",
    );
    reject(
        src,
        Options {
            profile: Profile::Core,
            ..external
        },
        "E302",
    );
    reject(
        include_str!("../../../tests/fail/foreign-buffer.gown"),
        Options::default(),
        "E301",
    );
}
