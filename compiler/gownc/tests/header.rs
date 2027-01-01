use gownc::{check, emit_header_files, Options};

fn library(src: &str) -> String {
    emit_header_files(
        &[src],
        Options {
            library: true,
            ..Default::default()
        },
        &[],
        None,
    )
    .unwrap()
}

#[test]
fn headers_keep_widths_order_and_permissions() {
    let src = include_str!("../../../examples/native/native.gown");
    let h = library(src);
    assert!(h.contains("struct gown_r0_Packet {\n    uint32_t field_Tag;\n    int64_t field_Amount;\n    uint32_t field_Count;"));
    assert!(h.contains("extern int64_t gown_amount(const struct gown_r0_Packet *p0_p);"));
    assert!(
        h.contains("extern bool gown_words(const uint32_t (*p0_src)[3], uint32_t (*p1_dst)[3]);")
    );
    assert!(h.contains("int64_t (*p1_apply)(int64_t)"));
    assert!(!h.contains(" next("));
    assert!(!h.contains("gown_release("));
    assert_eq!(h, library(src));
}

#[test]
fn callbacks_and_scalars_follow_the_checked_signature() {
    let h = library(include_str!("../../../tests/platform/callbacks.gown"));
    assert!(h.contains("extern void host_run(uint32_t (*p0_read)(void), void (*p1_emit)(uint32_t), void (*p2_done)(void));"));
    let h=library("package api\nextern \"C\" { func read_word(a &uint8, b &mut int16, signed int32, extra uint64) int64 }");
    assert!(h.contains("extern int64_t read_word(const uint8_t *p0_a, int16_t *p1_b, int32_t p2_signed, uint64_t p3_extra);"));
}

#[test]
fn header_generation_shares_the_rejection_path() {
    for src in [
        include_str!("../../../tests/fail/callback-escape.gown"),
        include_str!("../../../tests/fail/abi-private.gown"),
        include_str!("../../../tests/fail/abi-field-loan.gown"),
        include_str!("../../../tests/fail/abi-width.gown"),
        "package main\nextern \"C\" { func namespace(n int) int }\nfunc main(){}",
        "package main\n@repr(C) type R struct { N int }\nextern \"C\" { func store(p R) }\nfunc main(){}",
    ] {
        let error=check(src).unwrap_err();
        assert_eq!(emit_header_files(&[src],Options::default(),&[],None).unwrap_err().diagnostic,error);
    }
}

#[test]
fn nested_layout_emits_the_child_first_and_preserves_order() {
    let src = include_str!("../../../tests/platform/nested_layout.gown");
    let h = library(src);
    let child = h.find("struct gown_r0_Header {").unwrap();
    let parent = h.find("struct gown_r1_Frame {").unwrap();
    assert!(child < parent);
    assert!(h.contains(
        "uint8_t field_Ready;\n    struct gown_r0_Header field_Head;\n    uint16_t field_Tail;"
    ));
    let src = include_str!("../../../tests/pass/native-layout.gown");
    let ir = gownc::emit_llvm(src).unwrap();
    assert!(ir.contains("%record.1 = type { i8, %record.0, i16 }"));
    assert!(!ir.contains("@unsafe."));
    assert!(gownc::format_files(&[src]).is_ok());
}

#[test]
fn layout_queries_need_complete_visible_native_fields() {
    for (src, line) in [
        (
            include_str!("../../../tests/fail/native-layout-private.gown"),
            7,
        ),
        (include_str!("../../../tests/fail/native-alignment.gown"), 3),
    ] {
        let d = check(src).unwrap_err();
        assert_eq!((d.code, d.span.line), ("E301", line));
        assert_eq!(d, gownc::emit_llvm(src).unwrap_err());
        assert_eq!(
            d,
            emit_header_files(&[src], Options::default(), &[], None)
                .unwrap_err()
                .diagnostic
        );
    }
    let good = include_str!("../../../tests/pass/native-layout.gown");
    for (from, to, code) in [
        (
            "unsafe.Offsetof(frame.Head)",
            "unsafe.Offsetof(frame)",
            "E301",
        ),
        (
            "unsafe.Sizeof(frame)",
            "unsafe.Sizeof(frame.Missing)",
            "E101",
        ),
        ("Head Header", "Head Frame", "E301"),
        ("Head Header", "Head []byte", "E301"),
    ] {
        let bad = good.replace(from, to);
        let d = check(&bad).unwrap_err();
        assert_eq!(d.code, code, "{d}");
        assert_eq!(d, gownc::emit_llvm(&bad).unwrap_err());
    }
    let src = "package main\ntype Hidden struct { N int }\nfunc main() { var h Hidden; println(unsafe.Sizeof(h)) }";
    assert_eq!(check(src).unwrap_err().code, "E301");
}
