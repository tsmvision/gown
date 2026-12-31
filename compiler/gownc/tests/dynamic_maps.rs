use gownc::{check, check_with, emit_llvm, Options, Profile};

fn program(body: &str) -> String {
    format!("package main\nimport \"maps\"\nfunc main() {{ {body} }}")
}

fn rejected(source: &str, code: &str) {
    let error = check(source).expect_err(source);
    assert_eq!(error.code, code, "{source}: {error}");
    assert_eq!(emit_llvm(source).unwrap_err(), error);
}

#[test]
fn loans_are_rooted_at_the_map_and_end_at_last_use() {
    let source = include_str!("../../../tests/fail/map-entry.gown");
    rejected(source, "E201");
    let d = check(source).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (7, 6, 8)
    );
    rejected(include_str!("../../../tests/fail/map-range.gown"), "E201");
    rejected(include_str!("../../../tests/fail/map-take.gown"), "E201");
    rejected(
        include_str!("../../../tests/fail/map-key-moved.gown"),
        "E204",
    );
    let source = include_str!("../../../tests/fail/map-value.gown");
    rejected(source, "E202");
    assert!(check(source).unwrap_err().to_string().contains("maps.Take"));
    for (body, code) in [
        ("b:=m[1]; delete(m,1); println(len(b))", "E201"),
        (
            "b:=m[1]; view:=b[:]; m[2]=[]byte{4}; println(len(view))",
            "E201",
        ),
        ("b,_:=m[1]; other:=m; println(len(b))", "E201"),
        ("m[1]=m[1]", "E205"),
        ("b:=[]byte{1}; m[1]=b; println(b[0])", "E204"),
        ("r:=&m; r[1]=[]byte{2}", "E202"),
        ("b,ok:=maps.Take(m,1)", "E203"),
        ("b,ok:=maps.Take(&mut m,true)", "E102"),
        ("m[1]++", "E102"),
    ] {
        rejected(
            &program(&format!("var m map[int][]byte; m[1]=[]byte{{1}}; {body}")),
            code,
        );
    }
    let source=program("var m map[int][]byte; m[1]=[]byte{1}; if b,ok:=m[1]; ok {println(len(b))}; b:=m[1]; println(b[0]); x,_:=maps.Take(&mut m,1); x[0]=2; m[2]=x");
    emit_llvm(&source).unwrap();
}

#[test]
fn static_map_facts_follow_known_keys_and_entry_lengths() {
    rejected(include_str!("../../../tests/fail/map-bounds.gown"), "E104");
    for (body, code) in [
        (
            "var m map[string]int; key:=\"k\"; m[key]=0; println(1/m[\"k\"])",
            "E107",
        ),
        (
            "var m map[int]int; m[7]=2; delete(m,7); println(1/m[7])",
            "E107",
        ),
        (
            "var m map[float64]int; m[-0.0]=2; var x [2]int; println(x[m[0.0]])",
            "E104",
        ),
        ("var m map[bool]string; s:=m[false]; println(s[0])", "E104"),
        (
            "var m map[int][]byte; m[1]=[]byte{42}; b,_:=maps.Take(&mut m,1); println(b[1])",
            "E104",
        ),
        (
            "var m map[int]int; m[1]=7; maps.Take(&mut m,1); println(1/len(m))",
            "E107",
        ),
    ] {
        rejected(&program(body), code);
    }
    // An entry length need not equal the number of keys in its map.
    emit_llvm(&program(
        "var m map[int][]byte; m[0]=[]byte{1,2,3}; b:=m[0]; println(b[2])",
    ))
    .unwrap();
    emit_llvm("package main\nfunc get(key string) int {var m map[string]int; m[\"x\"]=0; m[key]=1; return 1/m[\"x\"]}\nfunc main(){println(get(\"x\"))}").unwrap();
}

#[test]
fn map_lowering_uses_one_layout_across_functions() {
    let source="package main\nfunc f(m &map[string]int) int{return m[\"literal\"]}\nfunc main(){var m map[string]int; key:=\"literal\"; m[key]=2; x:=f(m)}";
    let ir = emit_llvm(source).unwrap();
    assert!(ir.contains("call i64 @map.match("));
    assert!(!ir.contains("@map.get("));
    assert_eq!(ir.matches("define internal void @map.drop.i64(").count(), 1);
    let mut opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(source, opts).unwrap();
    opts.profile = Profile::Core;
    assert_eq!(check_with(source, opts).unwrap_err().code, "E302");
    for kind in [
        "map[[]byte]int",
        "map[string]map[string]int",
        "map[bool]chan int",
        "map[int][2]string",
        "map[int]error",
    ] {
        rejected(&program(&format!("var broken {kind}")), "E102");
    }
}

#[test]
fn borrowed_entry_cannot_escape_or_be_inserted_as_an_owned_key() {
    rejected(
        "package main\nfunc bad() &[]byte {var m map[int][]byte; v:=m[0]; return v}\nfunc main(){}",
        "E205",
    );
    let source =
        "package main\nfunc bad(key &string){var m map[string]int; m[key]++}\nfunc main(){}";
    rejected(source, "E205");
    for text in [
        include_str!("../../../examples/names.gown"),
        include_str!("../../../tests/pass/map-growth.gown"),
        include_str!("../../../tests/pass/map-records.gown"),
    ] {
        let ir = emit_llvm(text).unwrap();
        assert!(ir.contains("call void @map.erase("));
        assert!(ir.contains("call ptr @map.put("));
    }
}
