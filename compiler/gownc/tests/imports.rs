use gownc::{check, check_with, emit_llvm, emit_llvm_with, Options, Profile};

fn rejects(src: &str, code: &str) {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

fn rename(source: &str, path: &str, alias: &str) -> String {
    let default = path.rsplit('/').next().unwrap();
    source
        .replace(&format!("\"{path}\""), &format!("{alias} \"{path}\""))
        .replace(&format!("{default}."), &format!("{alias}."))
}

#[test]
fn all_bundled_packages_keep_their_symbols_under_aliases() {
    let cases: &[(&str, &[&str])] = &[
        (
            include_str!("../../../examples/string-search.gown"),
            &["strings"],
        ),
        (include_str!("../../../examples/atoi.gown"), &["strconv"]),
        (
            include_str!("../../../tests/pass/go-unicode.gown"),
            &["unicode"],
        ),
        (
            include_str!("../../../examples/packages.gown"),
            &["cmp", "slices"],
        ),
        (
            include_str!("../../../examples/sql.gown"),
            &["database/sql", "context"],
        ),
        (
            include_str!("../../../examples/http.gown"),
            &["net/http", "net/http/httptest", "io"],
        ),
        (include_str!("../../../examples/views.gown"), &["bytes"]),
        (
            include_str!("../../../examples/load-user.gown"),
            &["encoding/json", "fmt", "os"],
        ),
        (
            include_str!("../../../examples/read-file.gown"),
            &["errors", "os"],
        ),
        (
            include_str!("../../../tests/pass/scanner.gown"),
            &["bufio", "io", "os"],
        ),
    ];
    for &(src, packages) in cases {
        let mut renamed = src.to_string();
        for (i, path) in packages.iter().enumerate() {
            let next = rename(&renamed, path, &format!("pkg{i}"));
            assert_ne!(renamed, next, "{path}");
            renamed = next;
        }
        assert_eq!(
            emit_llvm(src).unwrap(),
            emit_llvm(&renamed).unwrap(),
            "{renamed}"
        );
    }
}

#[test]
fn aliases_cannot_bypass_ownership_or_profiles() {
    rejects(include_str!("../../../tests/fail/slice-alias.gown"), "E201");
    let src = include_str!("../../../examples/imports.gown");
    rejects(
        &src.replace("Reverse(&mut values)", "Reverse(values)"),
        "E203",
    );
    rejects(&src.replace("list.Index", "slices.Index"), "E101");
    rejects(&src.replace("order.Ordered", "cmp.Ordered"), "E101");
    rejects(&src.replace("order.Ordered", "list.Ordered"), "E102");
    rejects(&src.replace("values :=", "order :="), "E101");
    let writer = include_str!("../../../tests/fail/writer-escape.gown");
    rejects(
        &rename(&rename(writer, "net/http", "server"), "io", "stream"),
        "E207",
    );
    let test = rename(
        include_str!("../../../examples/sql.gown"),
        "database/sql",
        "dbpkg",
    );
    rejects(&test.replace("&dbpkg.DB", "&sql.DB"), "E101");
    let core = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    let err = check_with(src, core).unwrap_err();
    assert_eq!(err.code, "E302");
    assert_eq!(err, emit_llvm_with(src, core).unwrap_err());
}

#[test]
fn names_and_paths_must_be_unique() {
    let source = include_str!("../../../tests/fail/alias-import.gown");
    for src in [
        source.to_owned(),
        source.replace("data \"encoding/json\"", "ops \"slices\""),
    ] {
        let d = check(&src).unwrap_err();
        assert_eq!(d.span.line, 5);
        assert_eq!(d.related[0].0.line, 4);
        rejects(&src, "E101");
    }
    for alias in ["len", "main", "println"] {
        rejects(
            &format!("package main\nimport {alias} \"slices\"\nfunc main() {{}}"),
            "E101",
        );
    }
    check("package main\nimport b \"bytes\"\nfunc main() { var bytes b.Buffer; bytes.Reset() }")
        .unwrap();
    rejects(
        "package main\nimport b \"bytes\"\nfunc main() { var x bytes.Buffer }",
        "E101",
    );
}

#[test]
fn byte_search_is_shared_and_does_not_extend_borrows_after_the_call() {
    let src = include_str!("../../../examples/bytes.gown");
    assert_eq!(
        emit_llvm(src).unwrap(),
        emit_llvm(&rename(src, "bytes", "dataops")).unwrap()
    );
    let invalid = include_str!("../../../tests/fail/bytes-reset.gown");
    for op in ["Index", "LastIndex", "Count"] {
        let bad = invalid.replace("b.Index", &format!("b.{op}"));
        rejects(&bad, "E201");
        let d = check(&bad).unwrap_err();
        assert_eq!(
            (d.span.line, d.related[0].0.line, d.related[1].0.line),
            (9, 8, 10)
        );
    }
    let moved = include_str!("../../../tests/fail/fold-moved.gown");
    rejects(moved, "E204");
    assert_eq!(check(moved).unwrap_err().span.line, 8);
    for operation in [
        "Equal",
        "EqualFold",
        "Compare",
        "HasPrefix",
        "HasSuffix",
        "Contains",
        "Index",
        "LastIndex",
        "Count",
    ] {
        let program = |body: &str| {
            format!(
                "package main\nimport b \"bytes\"\nfunc main() {{ a := []byte{{255}}; {body} }}"
            )
            .replace("OP", operation)
        };
        let valid = program("b.OP(a, a); b.OP(a[:], a); a[0] = 0");
        check_with(
            &valid,
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            },
        )
        .unwrap();
        rejects(&program("b.OP(&mut a, a)"), "E102");
        rejects(&program("other := []int{0}; b.OP(a, other)"), "E102");
        rejects(&program("other := a; b.OP(other, a)"), "E204");
        rejects(&program("other := a; b.OP(a, other)"), "E204");
        rejects(&program("v := a[:]; a[0] = 0; b.OP(a, v)"), "E201");
    }
    rejects(
        &src.replace("bytes.Count(data, key)", "bytes.spaceAt(data, 0, 1)"),
        "E101",
    );
    rejects(
        &src.replace("bytes.Compare(key, data)", "bytes.matchesAt(key, data, 0)"),
        "E101",
    );
}

#[test]
fn binary_search_accepts_shared_views_and_preserves_their_last_use() {
    let source = include_str!("../../../examples/binary-search.gown");
    assert_eq!(
        emit_llvm(source).unwrap(),
        emit_llvm(&rename(source, "slices", "lookup")).unwrap()
    );
    let invalid = include_str!("../../../tests/fail/search-loan.gown");
    let d = check(invalid).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (8, 7, 9)
    );
    rejects(invalid, "E201");
    rejects(&source.replace("view, 2", "view, true"), "E102");
    rejects(&source.replace("view, 2", "view, uint32(2)"), "E102");
    rejects(&source.replace("values, 4", "&mut values, 4"), "E102");
    let library = r#"package search
import "slices"
func position(data &[]int, x int) int {
    index, found := slices.BinarySearch(data, x)
    if found { return index }
    return -1
}"#;
    let opts = Options {
        library: true,
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(library, opts).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..opts
    };
    let d = check_with(library, core).unwrap_err();
    assert_eq!(d.code, "E302");
    assert_eq!(d, emit_llvm_with(library, core).unwrap_err());
}

#[test]
fn decimal_conversion_uses_the_declared_shared_string_parameter() {
    let src = include_str!("../../../examples/atoi.gown");
    let bad = include_str!("../../../tests/fail/atoi-moved.gown");
    let d = check(bad).unwrap_err();
    assert_eq!((d.span.line, d.related[0].0.line), (8, 7));
    rejects(bad, "E204");
    rejects(&src.replace("Atoi(text)", "Atoi(42)"), "E102");
    rejects(&src.replace("Atoi(text)", "Atoi(&mut text)"), "E102");
    rejects(&src.replace("Atoi(text)", "Atoi(text, 10)"), "E102");
    rejects(&src.replace("Atoi(text)", "syntax()"), "E101");
    rejects(
        &src.replace("Atoi(text)", "ParseInt(text, true, 64)"),
        "E102",
    );
    rejects(&src.replace("Atoi(text)", "ParseUint(text, 10)"), "E102");
    rejects(
        include_str!("../../../tests/fail/parse-bool-moved.gown"),
        "E204",
    );
    let library = r#"package parse
import "strconv"
func number(text &string) int {
    value, _ := strconv.Atoi(text)
    return value
}"#;
    let opts = Options {
        library: true,
        profile: Profile::Alloc,
        ..Options::default()
    };
    let ir = emit_llvm_with(library, opts).unwrap();
    assert!(ir.contains("call { i64, %error } @gown.strconv.Atoi(ptr"));
    let hex = library.replace("Atoi(text)", "ParseInt(text, 0, 64)");
    check_with(&hex, opts).unwrap();
    emit_llvm_with(&hex, opts).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..opts
    };
    let err = check_with(library, core).unwrap_err();
    assert_eq!(err.code, "E302");
    assert_eq!(err, emit_llvm_with(library, core).unwrap_err());
}

#[test]
fn string_search_borrows_both_arguments_and_preserves_last_use() {
    let bad = include_str!("../../../tests/fail/string-search-loan.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (8, 7, 9)
    );
    rejects(bad, "E201");
    let valid = bad
        .replace("\ttext = \"new\"\n", "")
        .replace("view, \"b\"", "view, text");
    check(&valid).unwrap();
    rejects(&valid.replace("view, text", "view, 2"), "E102");
    rejects(&valid.replace("view, text", "&mut text, text"), "E102");
    rejects(
        &valid.replace("Index(view, text)", "matchAt(view, text, 0)"),
        "E101",
    );
    for args in ["text, moved", "moved, text"] {
        rejects(
            &valid
                .replace("view := &text", "moved := text")
                .replace("view, text", args),
            "E204",
        );
    }
    let lib = r#"package search
import "strings"
func locate(s &string) int { return strings.LastIndex(s, s) }"#;
    let opts = Options {
        library: true,
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(lib, opts).unwrap();
    let core = Options {
        profile: Profile::Core,
        ..opts
    };
    let err = check_with(lib, core).unwrap_err();
    assert_eq!(err.code, "E302");
    assert_eq!(err, emit_llvm_with(lib, core).unwrap_err());
}

#[test]
fn counting_and_comparison_accept_aliases_but_reject_moves_and_live_writes() {
    let src = r#"package main
import find "strings"
func main() {
    text := "猫猫"
    view := &text
    println(find.Count(text, view))
    text = "done"
}"#;
    for op in ["Count", "Compare"] {
        let src = src.replace("Count", op);
        let ir = emit_llvm(&src).unwrap();
        assert!(ir.contains(&format!("call i64 @gown.strings.{op}(ptr")));
        for args in ["text", "text, 1", "&mut text, view", "view, &mut text"] {
            rejects(&src.replace("text, view", args), "E102");
        }
        let moved = src.replace("view := &text", "view := text");
        for args in ["text, view", "view, text"] {
            rejects(&moved.replace("text, view", args), "E204");
        }
        let bad = include_str!("../../../tests/fail/string-search-loan.gown").replace("Index", op);
        for pair in ["view, \"b\"", "\"b\", view"] {
            let input = bad.replace("view, \"b\"", pair);
            rejects(&input, "E201");
            let d = check(&input).unwrap_err();
            assert_eq!(
                (d.span.line, d.related[0].0.line, d.related[1].0.line),
                (8, 7, 9)
            );
        }
    }
}

#[test]
fn comparator_calls_preserve_borrows_and_private_package_symbols() {
    let src = include_str!("../../../examples/comparator.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir, emit_llvm(&rename(src, "slices", "seq")).unwrap());
    for op in [
        "SortFunc",
        "BinarySearchFunc",
        "CompareFunc",
        "IsSortedFunc",
    ] {
        let target = format!("@gown.slices.{op}(");
        assert!(ir.lines().any(|line| line.contains(&target)
            && line.ends_with("ptr @gown.slices.ascending)")), "{op}");
    }
    assert!(!ir.contains("ptr @gown.ascending)"));
    let bad = include_str!("../../../tests/fail/comparator-loan.gown");
    rejects(bad, "E201");
    let d = check(bad).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (14, 13, 15)
    );
    for (old, new, expected) in [
        ("&mut values, descending", "values, descending", "E203"),
        ("view, 3, descending", "view, 3, slices.ascending", "E101"),
        (
            "view, 3, descending",
            "view, 3, func(x, y int) int { return values[0] }",
            "E101",
        ),
        (
            "view, 2, descending",
            "view, 2, func(a, b uint32) int { return 0 }",
            "E102",
        ),
        (
            "view, descending",
            "view, func(a, b int) uint32 { return 0 }",
            "E102",
        ),
        (
            "slices.SortFunc",
            "moved := values; slices.SortFunc",
            "E204",
        ),
    ] {
        rejects(&src.replace(old, new), expected);
    }
    let library = r#"package test
import "slices"
func reorder(data &mut []int, cmp func(int, int) int) {
    slices.SortFunc(data, cmp)
}"#;
    for profile in [Profile::Alloc, Profile::Core] {
        let options = Options {
            library: true,
            profile,
            ..Options::default()
        };
        if profile == Profile::Alloc {
            check_with(library, options).unwrap();
            assert!(emit_llvm_with(library, options)
                .unwrap()
                .contains("@gown.slices.SortFunc(ptr %a0, ptr %a1)"));
        } else {
            let d = check_with(library, options).unwrap_err();
            assert_eq!(d.code, "E302");
            assert_eq!(d, emit_llvm_with(library, options).unwrap_err());
        }
    }
}

#[test]
fn string_clone_returns_an_owner_and_keeps_raw_copy_private() {
    let src = include_str!("../../../examples/string-clone.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir, emit_llvm(&rename(src, "strings", "textops")).unwrap());
    assert!(ir.contains("call %buf @gown.strings.Clone(ptr"));
    assert!(ir.contains("call %buf @gown.internal.decodedText(ptr"));
    let invalid = include_str!("../../../tests/fail/string-clone-loan.gown");
    rejects(invalid, "E201");
    let d = check(invalid).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (8, 7, 9)
    );
    for (body, code) in [
        ("a := text; strings.Clone(text)", "E204"),
        ("a := strings.Clone(text); b := a; println(a)", "E204"),
        ("strings.Clone(&mut text)", "E102"),
        ("bytes := []byte{255}; strings.Clone(bytes)", "E102"),
        ("strings.Clone(1)", "E102"),
        ("strings.Clone()", "E102"),
        ("strings.cloneText(text)", "E101"),
        ("cloneText(text)", "E101"),
        ("strings.decodedText(text)", "E101"),
    ] {
        rejects(
            &format!("package main\nimport \"strings\"\nfunc main() {{ text := \"ok\"; {body} }}"),
            code,
        );
    }
    let lib = r#"package names
import "strings"
type Row struct { Name string }
func snapshot(r &Row) string { return strings.Clone(r.Name) }"#;
    let opts = Options {
        library: true,
        profile: Profile::Alloc,
        ..Options::default()
    };
    check_with(lib, opts).unwrap();
    let opts = Options {
        profile: Profile::Core,
        ..opts
    };
    let d = check_with(lib, opts).unwrap_err();
    assert_eq!(d.code, "E302");
    assert_eq!(d, emit_llvm_with(lib, opts).unwrap_err());
}

#[test]
fn predicate_search_requires_a_live_shared_input_and_boolean_result() {
    let src = include_str!("../../../examples/predicate-search.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir, emit_llvm(&rename(src, "slices", "search")).unwrap());
    let bad = include_str!("../../../tests/fail/predicate-loan.gown");
    for op in ["IndexFunc", "ContainsFunc"] {
        let invalid = bad.replace("IndexFunc", op);
        rejects(&invalid, "E201");
        let d = check(&invalid).unwrap_err();
        assert_eq!(
            (d.span.line, d.related[0].0.line, d.related[1].0.line),
            (8, 7, 9)
        );
        let program = |body: &str| {
            format!(
                r#"package main
import s "slices"
func find(n int) bool {{ return n < 0 }}
func main() {{ a := []int{{7}}; {body} }}"#
            )
            .replace("OP", op)
        };
        check_with(
            &program("s.OP(a, find); s.OP(a[:], find); a[0] = -1"),
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            },
        )
        .unwrap();
        for (body, code) in [
            ("s.OP(a, func(n int) int { return n })", "E102"),
            ("s.OP(a, func(n uint32) bool { return n == 1 })", "E102"),
            ("s.OP(&mut a, find)", "E102"),
            ("moved := a; s.OP(a, find)", "E204"),
            (
                "n := 7; s.OP(a, func(x int) bool { return x == n })",
                "E101",
            ),
        ] {
            rejects(&program(body), code);
        }
    }
}

#[test]
fn pairwise_comparisons_borrow_both_inputs_and_check_callback_results() {
    let src = include_str!("../../../examples/compare-func.gown");
    assert_eq!(
        emit_llvm(src).unwrap(),
        emit_llvm(&rename(src, "slices", "pairs")).unwrap()
    );
    let invalid = include_str!("../../../tests/fail/compare-func-loan.gown");
    let d = check(invalid).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (9, 8, 10)
    );
    for (op, correct, wrong) in [
        ("CompareFunc", "order", "same"),
        ("EqualFunc", "same", "order"),
    ] {
        let program = |body: &str| {
            format!(
                r#"package main
import s "slices"
func same(x, y int) bool {{ return x == y }}
func order(x, y int) int {{ return x - y }}
func main() {{ a := []int{{1}}; b := []int{{2}}; {body} }}"#
            )
            .replace("OP", op)
            .replace("GOOD", correct)
            .replace("BAD", wrong)
        };
        check(&program(
            "s.OP(a[:], a, GOOD); s.OP(a, b[:], GOOD); b[0] = 0; a[0] = 0",
        ))
        .unwrap();
        for (body, code) in [
            ("s.OP(a, b, BAD)", "E102"),
            ("s.OP(a, &mut b, GOOD)", "E102"),
            ("s.OP(a, b, func(n int) bool { return true })", "E102"),
            ("v := a[:]; a[0] = 9; s.OP(v, b, GOOD)", "E201"),
            ("v := b[:]; b[0] = 9; s.OP(a, v, GOOD)", "E201"),
            ("m := a; s.OP(a, b, GOOD)", "E204"),
            ("m := b; s.OP(a, b, GOOD)", "E204"),
        ] {
            rejects(&program(body), code);
        }
    }
}

#[test]
fn stable_sort_requires_a_writable_owner_and_preserves_its_bounds() {
    let src = include_str!("../../../examples/stable-sort.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir, emit_llvm(&rename(src, "slices", "seq")).unwrap());
    assert!(ir.contains("call void @gown.slices.SortStableFunc("));
    let invalid = include_str!("../../../tests/fail/stable-loan.gown");
    rejects(invalid, "E201");
    let d = check(invalid).unwrap_err();
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (8, 7, 9)
    );
    check(&invalid.replace("println(view[0])", "println(values[0])")).unwrap();
    for (old, new, code) in [
        ("&mut values, group", "values, group", "E203"),
        (
            "&mut values, group",
            "&mut values, func(a, b int) bool { return a < b }",
            "E102",
        ),
        (
            "&mut values, group",
            "&mut values, func(a, b uint32) int { return 1 }",
            "E102",
        ),
        (
            "&mut values, group",
            "&mut values, func(a, b int) int { return values[0] }",
            "E101",
        ),
        (
            "slices.SortStableFunc",
            "other := values; slices.SortStableFunc",
            "E204",
        ),
        ("println(values[i])", "println(values[6])", "E104"),
    ] {
        rejects(&src.replace(old, new), code);
    }
    let dynamic = r#"package test
import "slices"
func reorder(data &mut []int, cmp func(int, int) int) {
    end := len(data)
    slices.SortStableFunc(data, cmp)
    data[end] = 0
}"#;
    let opts = Options {
        profile: Profile::Alloc,
        library: true,
        ..Options::default()
    };
    let d = check_with(dynamic, opts).unwrap_err();
    assert_eq!((d.code, d.span.line), ("E104", 6));
    assert_eq!(emit_llvm_with(dynamic, opts).unwrap_err(), d);
    let valid = dynamic.replace("data[end]", "data[end - 1]");
    emit_llvm_with(&valid, opts).unwrap();
    assert_eq!(
        check_with(
            &valid,
            Options {
                profile: Profile::Core,
                ..opts
            }
        )
        .unwrap_err()
        .code,
        "E302"
    );
}

#[test]
fn heap_maintenance_is_private_and_preserves_the_exclusive_borrow() {
    let src = include_str!("../../../examples/comparator.gown");
    let with_local = src.replace(
        "func main() {",
        "func siftDown() {}\nfunc main() { siftDown()",
    );
    let ir = emit_llvm(&with_local).unwrap();
    assert!(ir.contains("call void @gown.slices.siftDown("));
    assert!(ir.contains("call void @gown.siftDown()"));
    let call = "slices.SortFunc(&mut values, descending)";
    rejects(
        &src.replace(call, "slices.siftDown(&mut values, 0, 3, descending)"),
        "E101",
    );
    rejects(
        &src.replace(
            call,
            "p := &values[0]; slices.SortFunc(&mut values, descending); println(*p)",
        ),
        "E201",
    );
}

#[test]
fn bundled_comparators_preserve_constraints_and_callback_selection() {
    let src = include_str!("../../../examples/compare.gown");
    let ir = emit_llvm(src).unwrap();
    let canonical = src
        .replace("order \"cmp\"", "\"cmp\"")
        .replace("order.", "cmp.");
    assert_eq!(emit_llvm(&canonical).unwrap(), ir);
    assert!(ir.contains("ptr @gown.cmp.Compare.uint32"));
    assert!(ir.contains("ptr @gown.cmp.Less.int"));
    assert!(!ir.contains("@calloc") && !ir.contains("cmp.Compare.bool"));
    let bad = include_str!("../../../tests/fail/compare-constraint.gown");
    for call in [
        "order.Compare(true, false)",
        "order.Less[bool](false, true)",
    ] {
        let invalid = bad.replace("order.Compare(true, false)", call);
        rejects(&invalid, "E102");
        let d = check(&invalid).unwrap_err();
        assert!(d.message.contains("order.") && d.related[0].1.contains("int | uint32"));
        assert_eq!((d.span.line, d.span.column, d.related[0].0.line), (6, 2, 3));
    }
    rejects(
        &src.replace("earlier(order.Less)", "earlier(order.Compare)"),
        "E102",
    );
    rejects(
        &src.replace("compareWords(order.Compare)", "compareWords(order.Less)"),
        "E102",
    );
    rejects(&src.replace("high, low", "high, uint32(0)"), "E102");
    rejects(&src.replace("order.Less", "order.Missing"), "E101");
    let list = r#"package main
import ("slices"; order "cmp")
func main() {
    data := []int{2, 1}
    slices.SortFunc(&mut data, order.Compare)
    if slices.EqualFunc(data, data, order.Less) { println(0) }
}"#;
    let ir = emit_llvm(list).unwrap();
    assert!(ir.contains("ptr @gown.cmp.Compare.int"));
    assert!(ir.contains("ptr @gown.cmp.Less.int"));
}

#[test]
fn extrema_borrow_inputs_and_reject_provably_empty_buffers_before_emission() {
    let src = include_str!("../../../examples/extrema.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir, emit_llvm(&rename(src, "slices", "items")).unwrap());
    let empty = include_str!("../../../tests/fail/empty-min.gown");
    let d = check(empty).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (8, 10));
    assert_eq!(d.related[0].0.line, 6);
    assert!(d.message.contains("nonempty"));
    for op in ["Min", "Max", "MinFunc", "MaxFunc"] {
        let call = if op.ends_with("Func") {
            format!("list.{op}(view, func(x, y int) int {{ return 0 }})")
        } else {
            format!("list.{op}(view)")
        };
        let program = empty.replace("list.Min(view)", &call);
        rejects(&program, "E104");
        rejects(&program.replace("make([]int, 0, 4)", "[]int{}"), "E104");
        rejects(
            &program.replace("view := data[:]", "view := list.Clone(data)"),
            "E104",
        );
        rejects(
            &program.replace("data := make([]int, 0, 4)", "var data []int"),
            "E104",
        );
        let grown = program.replace(
            "view := data[:]",
            "data = append(data, 42); view := data[:]",
        );
        emit_llvm(&grown).unwrap();
    }
    for (old, new, code) in [
        ("MinFunc(view, group)", "MinFunc(view, cmp.Less)", "E102"),
        ("Min(view)", "Min(&mut data)", "E102"),
        ("view := data[:]", "moved := data; view := data[:]", "E204"),
        (
            "println(slices.Min(view))",
            "p := &mut data[0]; println(slices.Min(data)); println(*p)",
            "E201",
        ),
    ] {
        rejects(&src.replace(old, new), code);
    }
    let code = "package main\nimport l \"slices\"\nfunc run(n int) int { a := make([]int, n, 0); return l.Max(a) }\nfunc main() {}";
    rejects(code, "E104");
    emit_llvm(&code.replace("n, 0", "n, 1")).unwrap();
}

#[test]
fn byte_predicate_views_retain_their_only_input_until_last_use() {
    let bad = include_str!("../../../tests/fail/byte-trim-loan.gown");
    for name in ["TrimFunc", "TrimLeftFunc", "TrimRightFunc"] {
        let src = rename(&bad.replace("TrimFunc", name), "bytes", "binaryData");
        rejects(&src, "E201");
        assert_eq!(check(&src).unwrap_err().span.line, 11);
        rejects(&src.replace("data[1] = 90", "part[0] = 90"), "E202");
        rejects(&src.replace("unicode.IsDigit", "unicode.ToUpper"), "E102");
        let good = src.replace(
            "data[1] = 90\n\tprintln(part[0])",
            "println(part[0])\n\tdata[1] = 90",
        );
        emit_llvm(&good).unwrap();
    }
}

#[test]
fn mapping_checks_the_callback_and_keeps_word_state_private() {
    let program = r#"package main
import b "bytes"
func keep(r int) int { return r }
func main() { a := []byte{65}; m := b.Map(keep, a); a[0] = 97; n := b.Title(m) }"#;
    emit_llvm(program).unwrap();
    rejects(
        &program.replace("int { return r }", "bool { return r > 0 }"),
        "E102",
    );
    rejects(
        &program.replace("b.Map(keep, a)", "b.Map(keep, &mut a)"),
        "E102",
    );
    rejects(&program.replace("m :=", "moved := a; m :="), "E204");
    let hidden = program.replace("b.Title(m)", "b.isSeparator(65)");
    assert_eq!(check(&hidden).unwrap_err(), emit_llvm(&hidden).unwrap_err());
}

#[test]
fn unicode_tables_are_private_and_work_without_an_allocator() {
    let core = Options {
        profile: Profile::Core,
        ..Options::default()
    };
    let program = r#"package main
import u "unicode"
func main() { n := u.To(u.LowerCase, 8490); a := u.ToUpper(n); b := u.IsUpper(a) }"#;
    let ir = emit_llvm_with(program, core).unwrap();
    assert_eq!(ir.matches("@.unicode.cases = private constant").count(), 1);
    assert!(!ir.contains("@malloc("));
    let plain = emit_llvm("package main\nfunc main() {}").unwrap();
    assert_eq!(
        ir.matches("@.unicode.categories = private constant")
            .count(),
        1
    );
    assert!(!plain.contains("@.unicode."));
    rejects(
        &program.replace("u.IsUpper(a)", r#"u.IsUpper("a")"#),
        "E102",
    );
    for expr in [
        "u.rangeField(0, 0)",
        "u.letterStart",
        "u.inCategory(65, 0, 1)",
    ] {
        let hidden = program.replace("u.IsUpper(a)", expr);
        assert_eq!(check(&hidden).unwrap_err(), emit_llvm(&hidden).unwrap_err());
    }
    let bad = include_str!("../../../tests/fail/unicode-string.gown");
    rejects(bad, "E102");
    assert_eq!(check(bad).unwrap_err().span.line, 6);
    let private = program.replace("u.To(u.LowerCase, 8490)", "u.caseRange(0, 1)");
    assert_eq!(
        check(&private).unwrap_err(),
        emit_llvm(&private).unwrap_err()
    );
}

#[test]
fn utf8_encoding_checks_the_writable_length_and_actual_encoding_width() {
    let example = include_str!("../../../tests/pass/go-utf8.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("@gown.utf8.DecodeRuneInString("));
    let bad = include_str!("../../../tests/fail/utf8-short.gown");
    rejects(bad, "E104");
    assert_eq!(check(bad).unwrap_err().span.line, 7);
    for (r, width) in [
        (0, 1),
        (127, 1),
        (128, 2),
        (2047, 2),
        (2048, 3),
        (65535, 3),
        (65536, 4),
        (1114111, 4),
        (1114112, 3),
        (-1, 3),
    ] {
        let program = bad
            .replace("128049", &r.to_string())
            .replace("3, 4", &format!("{width}, 4"));
        check(&program).unwrap();
        let short = program.replace(&format!("{width}, 4"), &format!("{}, 4", width - 1));
        rejects(&short, "E104");
    }
    let alias = rename(bad, "unicode/utf8", "u");
    rejects(&alias, "E104");
    let unknown = r#"package main
import "unicode/utf8"
func encode(dst &mut []byte, r int) int { return utf8.EncodeRune(dst, r) }
func main() { p := make([]byte, 4); println(encode(&mut p, 98)) }"#;
    emit_llvm(unknown).unwrap();
}
