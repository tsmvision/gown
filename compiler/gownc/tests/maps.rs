use gownc::{check, check_with, emit_llvm, Options, Profile};

fn program(body: &str) -> String {
    format!(
        r#"package main
func read(m &map[string]int) int {{ return m["k"] }}
func set(m &mut map[string]int) {{ m["k"] = 1 }}
func take(m map[string]int) {{}}
func main() {{ m := make(map[string]int); {body} }}"#
    )
}

#[test]
fn map_access_obeys_aliasing_and_move_rules() {
    for (body, code) in [
        (r#"m[1] = 3"#, "E102"),
        (r#"m["x"] = true"#, "E102"),
        (r#"x := &m["x"]"#, "E102"),
        ("println(cap(m))", "E102"),
        ("set(m)", "E203"),
        ("v, ok := len(m)", "E102"),
        (r#"x, x := m["k"]"#, "E101"),
        (r#"r := &m; r["k"]++"#, "E202"),
        (r#"r := &m; delete(r,"k")"#, "E202"),
        (r#"r := &m; m["k"] = 42; read(r)"#, "E201"),
        (r#"r := &m; delete(m,"k"); println(len(r))"#, "E201"),
        (r#"r := &mut m; println(m["k"]); set(r)"#, "E201"),
        (r#"take(m); n,ok := m["x"]"#, "E204"),
        (r#"other := m; m["k"] = 1"#, "E204"),
        (r#"if true { take(m) }; delete(m,"k")"#, "E204"),
        (r#"p := &m; x := *p"#, "E205"),
    ] {
        let s = program(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn zero_maps_and_explicit_borrows_work_in_alloc_only() {
    let src = program(
        r#"var other map[string]int; set(&mut other); r := &other;
        read(r); other["a"]--; m = other; take(m); m = make(map[string]int); read(m)"#,
    );
    let mut opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(&src, opts).unwrap();
    opts.profile = Profile::Core;
    assert_eq!(check_with(&src, opts).unwrap_err().code, "E302");
    let empty = emit_llvm("package main\nfunc main(){}").unwrap();
    assert!(!empty.contains("@map."));
    let basic = emit_llvm(&src).unwrap();
    assert!(basic.contains("@map.get("));
    assert!(!basic.contains("@gown.maps."));
}

fn with_maps(body: &str) -> String {
    program(body).replace("package main", "package main\nimport \"maps\"")
}

#[test]
fn map_clones_borrow_the_source_and_return_independent_owners() {
    let source = include_str!("../../../examples/map-clone.gown");
    let ir = emit_llvm(source).unwrap();
    let aliased = source
        .replace("import ", "import dict ")
        .replace("maps.", "dict.");
    assert_eq!(emit_llvm(&aliased).unwrap(), ir);
    assert!(!gownc::is_local_package_path("maps"));

    let source = with_maps(
        r#"r := &m; other := maps.Clone(r); set(&mut other);
        read(r); take(other); m = maps.Clone(m); set(&mut m)"#,
    );
    let mut opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(&source, opts).unwrap();
    gownc::emit_llvm_with(&source, opts).unwrap();
    opts.profile = Profile::Core;
    let d = check_with(&source, opts).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E302", 2));
    assert_eq!(d, gownc::emit_llvm_with(&source, opts).unwrap_err());
}

#[test]
fn map_clone_errors_precede_llvm_emission() {
    let source = include_str!("../../../tests/fail/map-clone-loan.gown");
    let d = check(source).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E201", 8, 11));
    assert_eq!((d.related[0].0.line, d.related[1].0.line), (7, 9));
    assert_eq!(emit_llvm(source).unwrap_err(), d);
    for (body, code) in [
        ("take(m); maps.Clone(m)", "E204"),
        ("other := maps.Clone(m); take(other); read(other)", "E204"),
        ("maps.Clone(&mut m)", "E102"),
        ("maps.Clone(1)", "E102"),
        ("var data []int; maps.Clone(data)", "E102"),
    ] {
        let s = with_maps(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn map_equality_accepts_shared_aliases_and_rejects_invalid_access() {
    let source =
        with_maps("r := &m; same := maps.Equal(m, r); if same && maps.Equal(r, r) { set(&mut m) }");
    let opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    gownc::emit_llvm_with(&source, opts).unwrap();
    let moved = include_str!("../../../tests/fail/map-equal-move.gown");
    let d = check(moved).unwrap_err();
    assert_eq!((d.code, d.span.line, d.related[0].0.line), ("E204", 8, 7));
    assert_eq!(emit_llvm(moved).unwrap_err(), d);
    for (body, code) in [
        ("other := m; maps.Equal(m, other)", "E204"),
        (
            "var n map[string]int; p := &mut m; maps.Equal(m, n); set(p)",
            "E201",
        ),
        (
            "var n map[string]int; p := &mut m; maps.Equal(n, m); set(p)",
            "E201",
        ),
        ("maps.Equal(m, &mut m)", "E102"),
        ("var b []int; maps.Equal(m, b)", "E102"),
        ("maps.Equal(m)", "E102"),
    ] {
        let s = with_maps(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn map_copy_requires_disjoint_storage_and_an_exclusive_destination() {
    let good =
        with_maps("var n map[string]int; p := &mut m; r := &n; maps.Copy(p, r); read(r); set(p)");
    let opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    gownc::emit_llvm_with(&good, opts).unwrap();
    let alias = include_str!("../../../tests/fail/map-copy-alias.gown");
    let d = check(alias).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E201", 7));
    assert_eq!((d.related[0].0.column, d.related[1].0.column), (12, 25));
    assert_eq!(emit_llvm(alias).unwrap_err(), d);
    for (body, code) in [
        ("maps.Copy(m, n)", "E203"),
        ("r := &m; maps.Copy(r, n)", "E203"),
        ("maps.Copy(&mut m, &mut n)", "E102"),
        ("maps.Copy(&mut m, 42)", "E102"),
        ("p := &m; maps.Copy(&mut m, n); read(p)", "E201"),
        ("p := &mut n; maps.Copy(&mut m, n); set(p)", "E201"),
        ("take(n); maps.Copy(&mut m, n)", "E204"),
        ("take(m); maps.Copy(&mut m, n)", "E204"),
    ] {
        let s = with_maps(&format!("var n map[string]int; {body}"));
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn map_predicates_are_typed_synchronous_and_shared() {
    let example = include_str!("../../../examples/map-predicate.gown");
    let ir = emit_llvm(example).unwrap();
    let alias = example
        .replace("\"maps\"", "dict \"maps\"")
        .replace("maps.", "dict.");
    assert_eq!(emit_llvm(&alias).unwrap(), ir);
    let bad = include_str!("../../../tests/fail/map-predicate-result.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E102", 7, 23));
    assert!(d.message.contains("func(int, int) bool"));
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    for test in [
        "func(x int) bool { return true }",
        "func(x int, y uint32) bool { return false }",
        "func(x, y int) {}",
        "func(x, y int) int { return 0 }",
    ] {
        let s = with_maps(&format!("maps.EqualFunc(m, m, {test})"));
        let d = check(&s).expect_err(test);
        assert_eq!(d.code, "E102", "{test}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
    for (prefix, suffix, code) in [
        ("take(m);", "", "E204"),
        ("p := &mut m;", "; set(p)", "E201"),
    ] {
        let s = with_maps(&format!(
            "{prefix} maps.EqualFunc(m, m, func(x,y int) bool {{ return x == y }}){suffix}"
        ));
        let d = check(&s).expect_err(prefix);
        assert_eq!(d.code, code);
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

fn bounds(body: &str) -> String {
    format!(
        r#"package main
import "maps"
func change(m &mut map[string]int) {{ m["k"] = 1 }}
func probe(n int, flag bool) {{
    var m map[string]int
    a := []int{{4, 5}}
    {body}
}}
func main() {{ probe(1, true) }}"#
    )
}

#[test]
fn map_constants_feed_the_same_pre_emission_checks_as_integer_literals() {
    for (s, line, column, code) in [
        (
            include_str!("../../../tests/fail/map-index.gown"),
            11,
            10,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/map-divisor.gown"),
            8,
            15,
            "E107",
        ),
    ] {
        let d = check(s).unwrap_err();
        assert_eq!((d.code, d.span.line, d.span.column), (code, line, column));
        assert_eq!(emit_llvm(s).unwrap_err(), d);
    }
    for (body, code) in [
        (r#"m["k"] = 1; m["k"] = 2; println(a[m["k"]])"#, "E104"),
        (r#"m["日"] = n; m[""] = n; println(a[len(m)])"#, "E104"),
        (
            r#"m["k"]++; m["k"]++; moved := m; println(a[moved["k"]])"#,
            "E104",
        ),
        (r#"p := &mut m; p["k"]--; println(a[m["k"]])"#, "E104"),
        (
            r#"m["k"] = n; delete(m, "k"); r := &m; println(7 % len(r))"#,
            "E107",
        ),
        (
            r#"m["k"] = -1; r := &m; data := make([]byte, r["k"])"#,
            "E105",
        ),
        (r#"m["k"] = 256; b := []byte{0}; b[0] = m["k"]"#, "E105"),
        (
            r#"m["k"] = 0; c := maps.Clone(m); c["k"]++; println(7 / m["k"])"#,
            "E107",
        ),
        (
            r#"m["k"] = n; m["k"] = n; println(1 / (len(m) - 1))"#,
            "E107",
        ),
        (
            r#"if flag { m["k"] = 1 } else { m["k"] = 2 }; println(1 / (len(m) - 1))"#,
            "E107",
        ),
        (
            r#"if flag { m["k"] = 2 } else { m["k"] = 2 }; println(a[m["k"]])"#,
            "E104",
        ),
        (
            r#"m["k"] = 2; for i := 0; i < n; i++ { m["k"] = 2 }; println(a[m["k"]])"#,
            "E104",
        ),
    ] {
        let s = bounds(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn map_checks_drop_uncertain_values_after_joins_and_external_writes() {
    for body in [
        r#"m["k"] = n; println(a[m["k"]])"#,
        r#"m["k"] = 2; p := &mut m; change(p); println(a[m["k"]])"#,
        r#"m["k"] = 2; if flag { m["k"] = 1 }; println(a[m["k"]])"#,
        r#"if flag { m["k"] = n }; println(1 / len(m))"#,
        r#"m["k"] = 2; for i := 0; i < n; i++ { m["k"]-- }; println(a[m["k"]])"#,
        r#"m["k"] = 2; m = make(map[string]int); println(a[m["k"]])"#,
        r#"m["k"] = 2; v := m["k"]; delete(m, "k"); println(v / (m["k"] + 1))"#,
        r#"m["k"] = 2; c := maps.Clone(m); c["k"]--; println(a[c["k"]])"#,
    ] {
        emit_llvm(&bounds(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn merged_lengths_and_reads_match_an_independent_dictionary() {
    use std::collections::HashMap;
    // Each of two keys can be absent, zero, or one in either input.
    for mut pattern in 0..81 {
        let mut body = String::from("var src map[string]int; ");
        let mut expected = HashMap::new();
        for owner in ["m", "src"] {
            for key in ["x", "y"] {
                let choice = pattern % 3;
                pattern /= 3;
                if choice > 0 {
                    let value = choice - 1;
                    body.push_str(&format!(r#"{owner}["{key}"] = {value}; "#));
                    expected.insert(key, value);
                }
            }
        }
        // A later update to src must never change m, including via references.
        body.push_str(r#"dst := &mut m; r := &src; maps.Copy(dst, r); src["x"] = 9; "#);
        for (expr, value) in [
            ("len(m)", expected.len()),
            (r#"m["x"]"#, *expected.get("x").unwrap_or(&0)),
            (r#"m["y"]"#, *expected.get("y").unwrap_or(&0)),
        ] {
            // The predicted value is exactly one past the end. One extra
            // element makes the same access legal.
            let s = bounds(&format!(
                "{body} data := make([]byte, {value}); println(data[{expr}])"
            ));
            let d = check(&s).expect_err(&s);
            assert_eq!(d.code, "E104", "{s}: {d}");
            assert!(d.message.contains(&format!(
                "index {value} is out of bounds for length {value}"
            )));
            assert_eq!(emit_llvm(&s).unwrap_err(), d);
            let valid = bounds(&format!(
                "{body} data := make([]byte, {}); println(data[{expr}])",
                value + 1
            ));
            emit_llvm(&valid).unwrap_or_else(|d| panic!("{valid}: {d}"));
        }
    }
}

#[test]
fn map_copy_handles_unknown_sources_and_independent_snapshots() {
    for body in [
        r#"var src map[string]int; change(&mut src); maps.Copy(&mut m, src); println(1 / m["k"])"#,
        r#"var src map[string]int; m["k"] = 2; src["k"] = n; maps.Copy(&mut m, src); println(a[m["k"]])"#,
        r#"var src map[string]int; src["k"] = 1; m["k"] = 2; maps.Copy(&mut m, src); println(a[m["k"]])"#,
        r#"m["k"] = 1; src := maps.Clone(m); src["k"] = 2; maps.Copy(&mut m, src); println(a[m["k"] - 1])"#,
    ] {
        emit_llvm(&bounds(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    for body in [
        r#"var src map[string]int; m["k"] = 2; src["v"] = n; maps.Copy(&mut m, src); println(a[m["k"]])"#,
        r#"m["k"] = 1; src := maps.Clone(m); src["k"] = 2; maps.Copy(&mut m, src); println(a[m["k"]])"#,
        r#"var src map[string]int; src["k"] = 2; maps.Copy(&mut m, src); m["k"]--; println(a[src["k"]])"#,
    ] {
        let s = bounds(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, "E104", "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn individual_map_entries_survive_partial_knowledge() {
    let s = include_str!("../../../tests/fail/map-partial.gown");
    let d = check(s).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E107", 5, 14));
    assert_eq!(emit_llvm(s).unwrap_err(), d);
    for (body, code) in [
        (r#"change(&mut m); m["k"] = 2; println(a[m["k"]])"#, "E104"),
        (
            r#"change(&mut m); delete(m, "k"); println(7 / m["k"])"#,
            "E107",
        ),
        (
            r#"m["k"] = 2; if flag { m["other"] = n }; println(a[m["k"]])"#,
            "E104",
        ),
        (
            r#"m["k"] = 2; for i := 0; i < n; i++ { m["other"]++ }; println(a[m["k"]])"#,
            "E104",
        ),
        (
            r#"change(&mut m); m["k"] = -1; c := maps.Clone(m); m["k"] = 1; println(a[c["k"]])"#,
            "E104",
        ),
        (
            r#"change(&mut m); m["k"] = 2; var dst map[string]int; maps.Copy(&mut dst, m); println(a[dst["k"]])"#,
            "E104",
        ),
        (
            r#"change(&mut m); delete(m, "k"); var dst map[string]int; dst["k"] = 2; maps.Copy(&mut dst, m); println(a[dst["k"]])"#,
            "E104",
        ),
        (
            r#"change(&mut m); var src map[string]int; src["k"] = 2; maps.Copy(&mut m, src); println(a[m["k"]])"#,
            "E104",
        ),
        (
            r#"change(&mut m); delete(m, "k"); if flag { m["u"] = 1 }; println(7 % m["k"])"#,
            "E107",
        ),
        (
            r#"change(&mut m); m["k"] = 256; data := []byte{0}; data[0] = m["k"]"#,
            "E105",
        ),
    ] {
        let s = bounds(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn partial_maps_never_default_an_unknown_key_or_infer_a_total_length() {
    for body in [
        r#"change(&mut m); m["other"] = 2; println(7 / m["k"])"#,
        r#"change(&mut m); delete(m, "other"); println(7 / len(m))"#,
        r#"change(&mut m); m["other"] = 1; println(7 / (len(m) - 1))"#,
        r#"change(&mut m); m["k"] = n; println(a[m["k"]])"#,
        r#"change(&mut m); if flag { m["k"] = 1 } else { delete(m, "k") }; println(7 / m["k"])"#,
        r#"change(&mut m); m["other"] = 1; var dst map[string]int; dst["k"] = 2; maps.Copy(&mut dst, m); println(a[dst["k"]])"#,
        r#"m["k"] = 2; if flag { delete(m, "k") }; println(a[m["k"]])"#,
        r#"if flag { m["k"] = 1 } else { m["other"] = 2 }; println(7 / m["k"])"#,
        r#"change(&mut m); delete(m, "k"); change(&mut m); println(7 / m["k"])"#,
    ] {
        emit_llvm(&bounds(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

fn dynamic(body: &str) -> String {
    format!(
        r#"package main
import dict "maps"
func change(m &mut map[string]int) {{ delete(m, "k") }}
func test(m &mut map[string]int, other &map[string]int, flag bool) {{
    {body}
}}
func main() {{}}"#
    )
}

#[test]
fn dynamic_map_lengths_identify_the_end_of_independent_allocations() {
    let bad = include_str!("../../../tests/fail/map-end.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E104", 9, 9));
    assert_eq!(d.related[0].0.column, 14);
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    for body in [
        "a := make([]int, len(m)); println(a[len(m)])",
        "a := make([]int, len(m) + 2); println(a[len(m) + 2])",
        "a := make([]byte, 0, len(m)); a[len(m)] = 7",
        "c := dict.Clone(m); a := make([]byte, len(c)); a[len(m)] = 7",
        "c := dict.Clone(m); d := dict.Clone(c); a := make([]byte, len(m)); a[len(d)] = 7",
        "c := dict.Clone(m); r := &c; a := make([]int, len(r)); println(a[len(c)])",
        r#"m["k"] = 3; a := make([]int, len(m)); m["k"]++; println(a[len(m)])"#,
        r#"delete(m, "k"); a := make([]int, len(m)); delete(m, "k"); println(a[len(m)])"#,
        r#"m["k"] = 1; a := make([]int, len(m)); var u map[string]int; u["k"] = 2; dict.Copy(m, u); println(a[len(m)])"#,
        r#"n := len(m); a := make([]int, n); delete(m, "k"); println(a[n])"#,
        "a := make([]int, len(m)); if flag { dict.Equal(m, other) }; println(a[len(m)])",
        "a := make([]int, 3); println(a[len(m) + 3])",
    ] {
        let s = dynamic(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, "E104", "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
    let s = dynamic("c := dict.Clone(m); a := make([]byte, len(c) + 1, len(m))");
    let d = check(&s).unwrap_err();
    assert_eq!(d.code, "E105");
    assert_eq!(emit_llvm(&s).unwrap_err(), d);
}

#[test]
fn a_changed_map_count_cannot_stand_in_for_an_earlier_read() {
    for body in [
        "a := make([]int, len(m)); println(a[len(other)])",
        "a := make([]int, len(m) + 1); println(a[len(m)])",
        "a := make([]int, len(m)); println(a[len(m) - 1])",
        r#"a := make([]int, len(m)); delete(m, "k"); println(a[len(m)])"#,
        r#"c := dict.Clone(m); a := make([]int, len(m)); delete(c, "k"); println(a[len(c)])"#,
        r#"c := dict.Clone(m); a := make([]int, len(c)); delete(m, "k"); println(a[len(m)])"#,
        r#"c := dict.Clone(m); a := make([]int, len(m)); if flag { delete(c, "k") }; println(a[len(c)])"#,
        r#"c := dict.Clone(m); a := make([]int, len(c)); c = make(map[string]int); println(a[len(c)])"#,
        r#"c := dict.Clone(m); dict.Copy(&mut c, other); a := make([]int, len(c)); println(a[len(m)])"#,
        r#"c := dict.Clone(m); c["extra"] = 1; a := make([]int, len(c)); println(a[len(m)])"#,
        r#"c := dict.Clone(m); change(m); a := make([]int, len(c)); println(a[len(m)])"#,
        "n := len(m); a := make([]int, n); a = append(a, 42); println(a[n])",
    ] {
        emit_llvm(&dynamic(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn known_keys_bound_an_unknown_map_length_from_below() {
    for (s, code, pos, note, min) in [
        (
            include_str!("../../../tests/fail/map-min-index.gown"),
            "E104",
            (7, 14),
            7,
            2,
        ),
        (
            include_str!("../../../tests/fail/map-min-length.gown"),
            "E105",
            (6, 10),
            5,
            1,
        ),
    ] {
        let d = check(s).unwrap_err();
        assert_eq!((d.code, (d.span.line, d.span.column)), (code, pos));
        assert_eq!(d.related[0].0.line, note);
        assert!(d.related[0].1.ends_with(&format!("at least {min}")));
        assert_eq!(emit_llvm(s).unwrap_err(), d);
    }
    for (body, code) in [
        (
            r#"m["x"] = other["y"]; a := []int{7}; println(a[len(m)])"#,
            "E104",
        ),
        (
            r#"m["x"]++; m[""]--; a := []int{0}; println(a[len(m) - 1])"#,
            "E104",
        ),
        (
            r#"m["x"]++; n := len(m); m["x"]--; a := "hi"; println(a[n + 1])"#,
            "E104",
        ),
        (
            r#"m["x"]++; a := make([]int, len(other), 1); println(a[len(m)])"#,
            "E104",
        ),
        (
            r#"m["x"]++; c := dict.Clone(m); delete(m, "x"); a := []int{7}; println(a[len(c)])"#,
            "E104",
        ),
        (
            r#"if flag { m["k"] = 1 } else { m["k"] = 2 }; a := make([]byte, len(m), 0)"#,
            "E105",
        ),
        (
            r#"m["k"] = 0; if flag { m["x"]++ }; a := make([]byte, 0, len(m) + 1152921504606846975)"#,
            "E105",
        ),
        (
            r#"var src map[string]int; src["k"]++; dict.Copy(m, src); a := make([]int, len(m), 0)"#,
            "E105",
        ),
        (
            r#"m["k"]++; m["x"]--; a := make([]int, len(m) - 1, 0)"#,
            "E105",
        ),
    ] {
        let s = dynamic(body);
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
}

#[test]
fn only_distinct_guaranteed_entries_contribute_to_the_lower_bound() {
    for body in [
        r#"m["k"]++; m["k"]++; a := [2]int{}; println(a[len(m)])"#,
        r#"m["k"]++; m["other"]--; delete(m, "k"); a := make([]byte, len(m), 1)"#,
        r#"if flag { m["k"]++ }; a := make([]int, len(m), 0)"#,
        r#"m["k"]++; change(m); a := []int{0}; println(a[len(m)])"#,
        r#"m["k"]++; a := []int{0}; println(a[len(m) - 1])"#,
        r#"m["k"]++; a := make([]byte, len(m) + 2, 3)"#,
        r#"m["k"]++; a := make([]byte, 0, len(m) + 1152921504606846974)"#,
        r#"m["k"]++; c := dict.Clone(m); delete(c, "k"); a := make([]int, len(c), 0)"#,
        r#"n := len(m); m["k"]++; a := []int{0}; println(a[n])"#,
        r#"m["k"]++; a := []int{0}; println(a[len(other)])"#,
    ] {
        emit_llvm(&dynamic(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn branch_cardinality_matches_every_pair_of_three_key_sets() {
    let assignments = |mask: u32| {
        (0..3)
            .filter(|i| (mask & (1 << i)) != 0)
            .map(|i| format!("m[\"key{i}\"] = n; "))
            .collect::<String>()
    };
    for left in 0u32..8 {
        for right in 0u32..8 {
            let body = format!(
                "if flag {{ {} }} else {{ {} }};",
                assignments(left),
                assignments(right)
            );
            let (x, y) = (left.count_ones(), right.count_ones());
            let min = x.min(y);
            let division = bounds(&format!("{body} println(42 / (len(m) - {min}))"));
            if x == y {
                let d = check(&division).expect_err(&division);
                assert_eq!(d.code, "E107");
                assert_eq!(emit_llvm(&division).unwrap_err(), d);
            } else {
                emit_llvm(&division).unwrap_or_else(|d| panic!("{division}: {d}"));
            }
            let access = |len| {
                bounds(&format!(
                    "{body} data := make([]int, {len}); println(data[len(m)])"
                ))
            };
            let bad = access(min);
            let d = check(&bad).expect_err(&bad);
            assert_eq!(d.code, "E104");
            assert_eq!(emit_llvm(&bad).unwrap_err(), d);
            let reachable = access(min + 1);
            emit_llvm(&reachable).unwrap_or_else(|d| panic!("{reachable}: {d}"));
        }
    }
}

#[test]
fn changes_after_a_join_update_only_proven_counts() {
    let bad = include_str!("../../../tests/fail/map-join.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E107", 10, 14));
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    let joined = r#"if flag { m["x"]++ } else { m["y"]++ };"#;
    for (body, code) in [
        ("c := maps.Clone(m); println(1 / (len(c) - 1))", "E107"),
        (
            "var c map[string]int; maps.Copy(&mut c, m); println(1 / (len(c) - 1))",
            "E107",
        ),
        (r#"m["x"] = n; data := make([]int, len(m), 0)"#, "E105"),
        (r#"m["k"] = n; m["x"] = n; println(a[len(m)])"#, "E104"),
        (
            r#"for i := 0; i < n; i++ { m["k"]++ }; data := make([]int, len(m), 0)"#,
            "E105",
        ),
    ] {
        let s = bounds(&format!("{joined} {body}"));
        let d = check(&s).expect_err(body);
        assert_eq!(d.code, code, "{body}: {d}");
        assert_eq!(emit_llvm(&s).unwrap_err(), d);
    }
    for body in [
        r#"m["x"] = 7; println(1 / (len(m) - 1))"#,
        r#"delete(m, "y"); println(1 / (len(m) - 1))"#,
        r#"var c map[string]int; c["x"]++; maps.Copy(&mut m, c); println(1 / (len(m) - 1))"#,
        r#"for i := 0; i < n; i++ { delete(m, "x") }; data := make([]int, len(m), 0)"#,
        r#"change(&mut m); println(1 / (len(m) - 1))"#,
        r#"delete(m, "x"); m["x"] = 1; println(a[len(m)])"#,
    ] {
        let s = bounds(&format!("{joined} {body}"));
        emit_llvm(&s).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}
