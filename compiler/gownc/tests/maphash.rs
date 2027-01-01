use gownc::{check, check_with, emit_llvm, emit_llvm_with, Options, Profile};

fn reject(src: &str, code: &str, line: usize) {
    let d = check(src).expect_err(src);
    assert_eq!((d.code, d.span.line), (code, line), "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

#[test]
fn seed_is_checked_when_used_after_initialization_or_reassignment() {
    let invalid = include_str!("../../../tests/fail/maphash-seed.gown");
    let alias = invalid
        .replace("import \"hash/maphash\"", "import m \"hash/maphash\"")
        .replace("maphash.", "m.");
    for body in [
        "println(m.String(key, \"word\"))",
        "var buf []byte; println(m.Bytes(key, buf))",
        "var h m.Hash; h.SetSeed(key)",
    ] {
        let src = alias.replace("println(m.String(key, \"word\"))", body);
        reject(&src, "E105", 7);
        let good = src.replace("var key m.Seed", "var key m.Seed; key = m.MakeSeed()");
        check(&good).unwrap();
    }
    assert_eq!(check(invalid).unwrap_err().span.column, 25);
    for name in ["seedWord", "checkSeed", "mix"] {
        let invalid =
            format!("package main\nimport m \"hash/maphash\"\nfunc main() {{ m.{name}() }}");
        reject(&invalid, "E101", 3);
    }
    check("package main\ntype Own struct { value int }\nfunc (v &mut Own) SetSeed(s int) { v.value = s }\nfunc main() { var h Own; h.SetSeed(0) }").unwrap();
}

#[test]
fn clone_is_explicit_and_mutation_needs_exclusive_access() {
    reject(
        include_str!("../../../tests/fail/maphash-moved.gown"),
        "E204",
        10,
    );
    reject(
        include_str!("../../../tests/fail/maphash-shared.gown"),
        "E203",
        6,
    );
    let src = include_str!("../../../tests/pass/go-maphash.gown");
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call i64 @gown.internal.maphash.seedWord()"));
    assert!(ir.contains("call i64 @gown.maphash.block("));
    assert!(ir.contains("call %buf @gown.binary.LittleEndian.AppendUint64("));
    assert!(ir.contains(if cfg!(windows) {
        "call i32 @rand_s("
    } else {
        "call i32 @getentropy("
    }));
    for profile in [Profile::Core, Profile::Alloc] {
        let options = Options {
            profile,
            ..Options::default()
        };
        let d = check_with(src, options).unwrap_err();
        assert_eq!(d.code, "E302");
        assert_eq!(emit_llvm_with(src, options).unwrap_err(), d);
    }
    let small = emit_llvm("package main\nfunc main() {}").unwrap();
    assert!(!small.contains("@rand_s(") && !small.contains("@getentropy("));
}
