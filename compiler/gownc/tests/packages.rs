use gownc::{check, emit_llvm};

#[test]
fn escaping_preserves_the_input_and_keeps_byte_conversion_private() {
    let src = include_str!("../../../tests/pass/go-escape.gown");
    check(src).unwrap();
    let aliased = src
        .replace("\"net/url\"", "query \"net/url\"")
        .replace("url.", "query.");
    emit_llvm(&aliased).unwrap();
    for call in [
        "html.decodedText(data)",
        "url.decodedText(data)",
        "url.valid(data)",
        "html.cloneText(\"bad\")",
    ] {
        let program = format!(
            "package main\nimport (\"html\"; \"net/url\")\nfunc main() {{ var data []byte; {call} }}"
        );
        generic_error(&program, "E101");
    }
    generic_error(
        include_str!("../../../tests/fail/escape-input-moved.gown"),
        "E204",
    );
    for path in ["html", "net/url"] {
        assert!(!gownc::is_local_package_path(path));
    }
}

#[test]
fn generic_calls_are_checked_and_specialized() {
    let source = include_str!("../../../examples/packages.gown");
    let ir = emit_llvm(source).unwrap();
    assert_eq!(ir.matches("define internal i64 @gown.Min.int(").count(), 1);
    assert_eq!(ir.matches("call i64 @gown.Min.int(").count(), 2);
    for (a, b, code) in [
        ("Min(a[0], b[1])", "Min(true, false)", "E102"),
        ("Min(a[0], b[1])", "Min(2, true)", "E102"),
        ("Min[int](a[0], b[0])", "Min[int](a[0], true)", "E102"),
        ("slices.Sort(&mut b)", "slices.Sort(b)", "E203"),
        ("slices.Sort(&mut b)", "slices.Missing(b)", "E101"),
        ("\"cmp\"", "\"missing\"", "E101"),
        ("\"cmp\"", "\"slices\"", "E101"),
    ] {
        let s = source.replace(a, b);
        assert_eq!(check(&s).unwrap_err().code, code, "{s}");
        assert_eq!(emit_llvm(&s).unwrap_err().code, code);
    }
}
#[test]
fn multiple_assignment_is_checked_before_stores() {
    check("package main\nfunc main(){ a := 1; b := 2; a,b = b,a }").unwrap();
    for p in ["a,b = a", "a,b = a,true", "a,b = a,b,a"] {
        let s = format!("package main\nfunc main(){{ a := 1; b := 2; {p} }}");
        assert_eq!(check(&s).unwrap_err().code, "E102");
    }
}

fn generic_error(source: &str, code: &str) {
    let e = check(source).expect_err(source);
    assert_eq!(e.code, code, "{source}: {e}");
    assert_eq!(emit_llvm(source).unwrap_err(), e);
}

#[test]
fn scalar_specializations_preserve_borrow_modes() {
    let src = include_str!("../../../examples/generic-borrows.gown");
    let ir = emit_llvm(src).unwrap();
    for signature in [
        "void @gown.Swap.bool(ptr %a0, ptr %a1)",
        "i64 @gown.Equal.int(ptr %a0, ptr %a1)",
        "void @gown.Raise.uint32(ptr %a0, i32 %a1)",
    ] {
        assert!(ir.contains(signature), "{signature}");
    }
    for (from, to, code) in [
        ("Swap(&mut a, &mut b)", "Swap(&mut a, &mut a)", "E201"),
        ("Swap(&mut a, &mut b)", "Swap(a, &mut b)", "E203"),
        ("Swap(&mut a, &mut b)", "Swap(&mut a, &mut missing)", "E101"),
        ("Swap(&mut a, &mut b)", "r := &a; Swap(r, &mut b)", "E203"),
        (
            "Swap(&mut a, &mut b)",
            "r := &a; Swap(&mut a, &mut b); println(*r)",
            "E201",
        ),
        ("Swap(&mut yes, &mut no)", "Swap(&mut yes, &mut a)", "E102"),
        ("Raise(&mut b, 42)", "Raise(&mut b, true)", "E102"),
        ("Raise(&mut b, 42)", "Raise[bool](&mut b, true)", "E102"),
        ("Raise(&mut b, 42)", "go Raise(&mut b, 42)", "E207"),
        ("Equal(a, b)", "Equal(&mut a, b)", "E102"),
        ("*a == *b", "*a < *b", "E102"),
        ("a, b &mut T", "a, b &T", "E202"),
    ] {
        generic_error(&src.replace(from, to), code);
    }
    check(&src.replace("Equal(a, b)", "Equal(a, a)")).unwrap();
}

#[test]
fn generic_inference_evaluates_indices_once() {
    let src = include_str!("../../../tests/pass/generic-indices.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 2);
    assert_eq!(ir.matches("call i32 @gown.Replace.uint32(").count(), 2);
    assert!(!ir.contains("@calloc"));
    generic_error(&src.replace("words[Index(&mut count)]", "words[2]"), "E104");
    generic_error(
        include_str!("../../../tests/fail/generic-alias.gown"),
        "E201",
    );
}

#[test]
fn explicit_type_sets_emit_exactly_the_declared_instances() {
    let source = include_str!("../../../examples/type-sets.gown");
    let ir = emit_llvm(source).unwrap();
    for (signature, count) in [
        ("define internal void @gown.Raise.int(", 1),
        ("define internal void @gown.Raise.uint32(", 1),
        ("define internal void @gown.Raise.bool(", 0),
        ("define internal i64 @gown.Same.bool(", 1),
        ("define internal i64 @gown.Same.uint32(", 1),
        ("define internal i64 @gown.Same.int(", 0),
    ] {
        assert_eq!(ir.matches(signature).count(), count, "{signature}");
    }
    assert!(!ir.contains("@calloc"));
    let single = "package main\nfunc No[T bool](x T) bool { return !x }\nfunc main() { No(false) }";
    check(single).unwrap();
    generic_error(&single.replace("No(false)", "No(1)"), "E102");
    check(&source.replace("int | uint32", "int64 |\nuint32")).unwrap();
    check(&source.replace("bool | uint32", "bool | uint32 | int")).unwrap();
}

#[test]
fn type_set_diagnostics_locate_the_conflicting_term_and_call() {
    let duplicate = include_str!("../../../tests/fail/set-duplicate.gown");
    let d = check(duplicate).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (3, 32));
    assert_eq!(d.related[0].0.column, 17);
    assert!(d.help.unwrap().contains("int64"));
    generic_error(duplicate, "E102");
    let bad = include_str!("../../../tests/fail/set-mismatch.gown");
    for call in ["Identity(true)", "Identity[bool](true)"] {
        let source = bad.replace("Identity(true)", call);
        generic_error(&source, "E102");
        let d = check(&source).unwrap_err();
        assert_eq!((d.span.line, d.related[0].0.line), (8, 3));
        assert!(d.related[0].1.contains("int | uint32"));
    }
    for (domain, code) in [
        ("bool | bool", "E102"),
        ("any | int", "E102"),
        ("int | comparable", "E102"),
        ("uint32 |", "E002"),
        ("| int", "E002"),
        ("int || uint32", "E002"),
        ("int | Other", "E102"),
    ] {
        generic_error(&bad.replace("int | uint32", domain), code);
    }
    let unused =
        "package main\nfunc Less[T int | bool](a, b T) bool { return a < b }\nfunc main() {}";
    generic_error(unused, "E102");
    let d = check(unused).unwrap_err();
    assert!(d
        .related
        .iter()
        .any(|(_, note)| note.contains("Less[bool]")));
}

#[test]
fn type_set_inference_preserves_borrows_and_side_effects() {
    let source =
        include_str!("../../../tests/pass/generic-indices.gown").replace("T any", "T int | uint32");
    let ir = emit_llvm(&source).unwrap();
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 2);
    let source =
        include_str!("../../../tests/fail/generic-alias.gown").replace("T any", "T int | uint32");
    assert!(source.contains("T int | uint32"));
    generic_error(&source, "E201");
    let source = include_str!("../../../examples/type-sets.gown");
    generic_error(&source.replace("Raise(&mut word,", "Raise(word,"), "E203");
}

#[test]
fn typed_locals_are_specialized_only_in_their_declaring_function() {
    let src = include_str!("../../../examples/generic-locals.gown");
    let ir = emit_llvm(src).unwrap();
    for ty in ["int", "uint32", "bool"] {
        assert!(ir.contains(&format!("@gown.Take.{ty}(")));
    }
    assert!(!ir.contains("@calloc"));
    let nested = "package main
type Item struct { n int }
func Pick[Item any](x Item) Item {
    var result Item
    for i := 0; i < 1; i++ {
        var saved Item = x
        var yes bool = true
        if yes {
            var copy Item = saved
            result = copy
        } else {
            var empty Item
            result = empty
        }
    }
    return result
}
func main() { var row Item; row.n = Pick(42); println(row.n) }";
    emit_llvm(nested).unwrap();
    generic_error(
        &nested.replace("var empty Item", "var empty Missing"),
        "E101",
    );
    generic_error(
        &src.replace("return saved", "p := &saved; saved = empty; return *p"),
        "E201",
    );
    check(&src.replace("return saved", "p := &saved; saved = *p; return saved")).unwrap();
}

#[test]
fn invalid_generic_local_points_to_the_initializer_and_unused_instance() {
    let src = include_str!("../../../tests/fail/generic-local.gown");
    generic_error(src, "E102");
    let d = check(src).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (4, 16));
    assert!(d.message.contains("expected 'bool'"));
    assert!(d
        .related
        .iter()
        .any(|(at, note)| at.line == 3 && note.contains("One[bool]")));
}

#[test]
fn generic_result_lists_preserve_each_specialized_type() {
    let src = include_str!("../../../examples/generic-results.gown");
    let ir = emit_llvm(src).unwrap();
    for signature in [
        "{ i32, i32 } @gown.Bounds.uint32",
        "{ i64, i64 } @gown.Bounds.int",
        "{ i32, i64 } @gown.Replace.uint32",
        "{ i64, i64 } @gown.Replace.bool",
    ] {
        assert!(ir.contains(signature), "{signature}");
    }
    assert_eq!(
        ir.matches("call { i32, i64 } @gown.Replace.uint32").count(),
        1
    );
    let mixed = "package main
func Tagged[Item any](v Item) (n int64, value Item, id uint32, ok bool) {
    value = v
    id = 4294967295
    return
}
func main(){ _, flag, id, _ := Tagged(true); if flag { println(id) } }";
    let ir = emit_llvm(mixed).unwrap();
    assert!(ir.contains("{ i64, i32, i32, i64 } @gown.Tagged.uint32"));
    generic_error(&mixed.replace("id uint32", "id string"), "E102");
    generic_error(&src.replace("lo, hi :=", "lo, hi, extra :="), "E102");
    generic_error(
        &src.replace("println(top)", "println(Bounds(1, 2))"),
        "E102",
    );
    generic_error(
        &src.replace("old, changed :=", "r := &top; old, changed :=")
            .replace("if changed", "println(*r); if changed"),
        "E201",
    );
    generic_error(&src.replace("slot &mut T", "slot &T"), "E202");
    generic_error(
        &src.replace(
            "func main() {",
            "func use(cb func(int, int) int) {}\nfunc main() { use(Bounds);",
        ),
        "E102",
    );
}

#[test]
fn generic_result_error_identifies_the_position_and_instance() {
    let src = include_str!("../../../tests/fail/generic-result.gown");
    generic_error(src, "E103");
    let d = check(src).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (4, 13));
    assert!(d.message.contains("return value 2"));
    assert!(d
        .related
        .iter()
        .any(|(at, note)| at.line == 3 && note.contains("Read[int]")));
    check(&src.replace("*x, *x", "*x, true")).unwrap();
}

#[test]
fn generic_inference_skips_fixed_inputs_without_reordering_or_repeating_them() {
    let src = include_str!("../../../examples/generic-inputs.gown");
    let ir = emit_llvm(src).unwrap();
    assert_eq!(ir.matches("call i64 @gown.Record(").count(), 3);
    assert!(ir.contains("call i32 @gown.Update.uint32("));
    assert!(ir.contains("call i64 @gown.Choose.bool("));
    let explicit = src.replace("old := Update(", "old := Update[uint32](");
    assert_eq!(ir, emit_llvm(&explicit).unwrap());
    let more = "package main
func Pick[V any](n uint32, flag &bool, x &V, y V, count &mut int64) V {
    *count++
    if *flag { return *x }
    return y
}
func main() {
    var flag bool
    var count int
    v := -1
    println(Pick(4294967295, flag, v, 7, &mut count))
}";
    let ir = emit_llvm(more).unwrap();
    assert!(ir.contains("call i64 @gown.Pick.int(i32 4294967295, ptr"));
    for (from, to, code) in [
        ("flag, v", "v, v", "E102"),
        ("flag, v", "flag, true", "E102"),
        ("flag, v, 7, &mut count", "flag", "E102"),
        ("v, 7", "v, true", "E102"),
        ("7, &mut count", "7, count", "E203"),
        ("n uint32", "n string", "E102"),
        ("x &V, y V", "x &int, y int", "E102"),
    ] {
        generic_error(&more.replace(from, to), code);
    }
}

#[test]
fn generic_fixed_and_inferred_borrows_share_the_same_alias_check() {
    let src = include_str!("../../../tests/fail/generic-input-alias.gown");
    for call in ["Save(", "Save[int]("] {
        let case = src.replace("Save(", call);
        generic_error(&case, "E201");
        let d = check(&case).unwrap_err();
        assert_eq!((d.span.line, d.related.len()), (10, 2));
        assert!(d.related[0].0.column < d.related[1].0.column);
        check(
            &case
                .replace("n := 1", "n := 1; var other int")
                .replace("&mut n, 42", "&mut other, 42"),
        )
        .unwrap();
    }
    generic_error(&src.replace("Save(&mut n", "Save(n"), "E203");
}

#[test]
fn forwarded_type_arguments_select_the_enclosing_instance_once() {
    let src = include_str!("../../../examples/generic-forward.gown");
    let ir = emit_llvm(src).unwrap();
    for ty in ["int", "uint32", "bool"] {
        assert_eq!(ir.matches(&format!("@gown.Replace.{ty}(")).count(), 2);
    }
    assert_eq!(ir.matches("call i64 @gown.Index(").count(), 1);
    assert_eq!(
        ir,
        emit_llvm(&src.replace("Replace[T]", "Replace")).unwrap()
    );
    generic_error(&src.replace("Replace[T]", "Replace[Value]"), "E002");
    generic_error(&src.replace("dst &mut T", "dst &T"), "E203");
    generic_error(
        &src.replace(
            "println(Take(&mut n))",
            "p := &n; Take(&mut n); println(*p)",
        ),
        "E201",
    );
    let zero = "package main
func Id[V any](x V) V { return x }
func Zero[Word int | uint32](sample Word) Word { return Id[Word](0) }
func main() { println(Zero[uint32](1)) }";
    let ir = emit_llvm(zero).unwrap();
    assert!(ir.contains("call i32 @gown.Id.uint32(i32 0)"));
    generic_error(&zero.replace("Id[Word](0)", "Id(0)"), "E103");
}

#[test]
fn forwarded_arguments_check_both_constraints_and_do_not_leak_into_literals() {
    let src = include_str!("../../../tests/fail/generic-forward.gown");
    generic_error(src, "E102");
    let d = check(src).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (6, 9));
    assert!(d.message.contains("Number") && d.message.contains("bool"));
    assert_eq!((d.related[0].0.line, d.related[1].0.line), (3, 5));
    assert!(d.related[1].1.contains("Forward[bool]"));
    check(&src.replace("T any", "T int | uint32")).unwrap();
    let literal = "package main
func Id[V any](x V) V { return x }
func apply(f func(int) int) { f(1) }
func Outer[T any](x T) T {
    apply(func(n int) int { return Id[int](n) })
    return Id[T](x)
}
func main() { Outer(true) }";
    emit_llvm(literal).unwrap();
    generic_error(&literal.replace("Id[int](n)", "Id[T](n)"), "E002");
    generic_error(&literal.replace("Outer(true)", "Id[T](true)"), "E002");
}
