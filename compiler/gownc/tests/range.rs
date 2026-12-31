use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        "package main
func view(xs &[]int) &[]int {{ return xs[:] }}
func take(xs []int) {{}}
func change(xs &mut []int) {{ xs[0]++ }}
func main() {{
    data := []int{{3, 4}}
    {body}
}}"
    )
}

fn reject(body: &str, code: &str) {
    let s = program(body);
    let e = check(&s).expect_err(body);
    assert_eq!(e.code, code, "{body}: {e}");
    assert_eq!(e.span.line, 7);
    assert_eq!(emit_llvm(&s).unwrap_err().to_string(), e.to_string());
}

#[test]
fn range_accepts_all_binding_forms_and_typed_bodies() {
    for body in [
        "for range data {}; data[0]++",
        "for i := range data { println(data[i]); i++ }; i := 9",
        "for i, _ := range data[:] { println(i) }",
        "for _, v := range view(data) { v++; println(v) }; v := 2",
        "for i, v := range data { println(i+v) }; take(data)",
        "r := &data; for i, v := range r { println(i+v) }",
        "p := &mut data; for i, v := range p { println(i+v) }; p[0]++",
        "var z []int; for _, v := range z { println(v) }",
        "for range data { data = append(data,7); break }",
        "for _, v := range data { if v == 4 { take(data); return } }",
        "for range data { for range data { break }; continue }",
    ] {
        check(&program(body)).unwrap();
    }
    let ir = emit_llvm(&program("for _, v := range view(data) { println(v) }")).unwrap();
    assert_eq!(ir.matches("call %buf @gown.view(").count(), 1);
    assert!(ir.contains("call ptr @buf.at("));
    for s in [
        include_str!("../../../examples/range.gown"),
        include_str!("../../../tests/pass/range-cleanup.gown"),
    ] {
        check(s).unwrap();
    }
}

#[test]
fn range_prevents_mutation_and_consumption_until_last_use() {
    for body in [
        "for i := range data { data[i]++ }",
        "for _, x := range data { data = append(data,x) }",
        "for i, v := range data[:] { data[i] = v }",
        "for range view(data) { change(&mut data) }",
        "for _, v := range data { if v == 4 { data[0]++; continue } }",
        "r := data[:]; for range r { data = []int{} }",
        "p := &mut data; for range p { p[0]++ }",
        "r := &mut data[0]; for range data { println(*r) }",
        "other := []int{1}; for range data { copy(&mut data,other) }",
    ] {
        reject(body, "E201");
    }
    reject("for range data { take(data) }", "E204");
    reject("take(data); for range data {}", "E204");
    let e = check(include_str!("../../../tests/fail/range-loan.gown")).unwrap_err();
    assert_eq!(e.span.line, 6);
    assert_eq!(e.related[0].0.line, 5);
    assert!(e
        .related
        .iter()
        .any(|(_, msg)| msg.contains("loop iteration")));
}

#[test]
fn range_checks_syntax_type_scope_and_explicit_indices() {
    for (body, code) in [
        ("for range {}", "E002"),
        ("for i, v, k := range data {}", "E002"),
        ("for i = range data {}", "E002"),
        ("for _, _ := range data {}", "E101"),
        ("for _ := range data {}", "E101"),
        ("for i, i := range data {}", "E101"),
        ("for data := range data {}", "E101"),
        ("for i := range data {}; println(i)", "E101"),
        ("for range missing {}", "E101"),
        ("for range 123 {}", "E102"),
        ("s := \"abc\"; for range s {}", "E102"),
        ("for range []int{1, 2} {}", "E102"),
        // A range key is a loan. Inserting it consumes a string before
        // the map write can be checked. A literal isolates the write.
        ("var m map[string]int; for k := range m { m[k]++ }", "E205"),
        (r#"var m map[string]int; for range m { m["x"]++ }"#, "E201"),
        ("for range data { println(data[2]) }", "E104"),
        (
            "for _, v := range data { data[len(data)]++ ; break }",
            "E104",
        ),
    ] {
        reject(body, code);
    }
}

#[test]
fn generic_locals_specialize_in_range_bodies() {
    check(
        "package main
func last[T any](x T) T {
    data := []int{1}
    for range data {
        var saved T = x
        return saved
    }
    return x
}
func main() { if last(true) { println(last(2)) } }",
    )
    .unwrap();
}

#[test]
fn range_preserves_fixed_element_width_and_needs_no_runtime() {
    use gownc::{check_with, emit_llvm_with, Options, Profile};
    check(include_str!("../../../examples/range-arrays.gown")).unwrap();
    let opts = Options {
        profile: Profile::Core,
        library: true,
        ..Options::default()
    };
    let s = include_str!("../../../tests/platform/arrays.gown");
    check_with(s, opts).unwrap();
    let ir = emit_llvm_with(s, opts).unwrap();
    assert!(ir.contains("define i32 @range_words("));
    assert!(ir.contains("define i64 @range_signed("));
    assert!(!ir.contains("%buf"));
    assert!(!ir.contains("@calloc"));
    for body in [
        "var a [0]uint32; for _, v := range a { var w uint32 = v }",
        "var a [2]uint32; for i, v := range a { var x int = i; var y uint32 = v }",
        "var a [3]int; r := &a; for _, v := range r { println(v) }; a[0]++",
        "var a [1]int; p := &mut a; for range p { break }; p[0]++",
        "var a [4]int; b := a; for i, v := range a { b[i] = v }",
        "var a [4]int; for i := range a { a[i]++; break }",
    ] {
        check(&program(body)).unwrap();
    }
    reject(
        "var a [2]uint32; for _, v := range a { var x int = v }",
        "E102",
    );
    reject(
        "var a [2]int; for i := range a { var x uint32 = i }",
        "E102",
    );
}

#[test]
fn range_array_loans_cover_index_only_and_zero_binding_loops() {
    for body in [
        "var a [2]int; for i := range a { a[i]++ }",
        "var a [2]int; for range a { a[0]++ }",
        "var a [2]int; for _, v := range a { a = [2]int{v, 3} }",
        "var a [2]int; r := &mut a[1]; for range a { println(*r) }",
        "var a [2]int; p := &mut a; for range p { p[0]++ }",
    ] {
        reject(body, "E201");
    }
    reject("var a [1]int; for range a { println(a[1]) }", "E104");
}

#[test]
fn range_values_agree_across_every_initialized_element() {
    for body in [
        "var a [2]int; for _, v := range a { println(42/v) }",
        "a := [3]int{7,7,7}; for _, v := range a { println(42/(v-7)) }",
        "var a [1]uint32; r := &a; for _, v := range r { println(42/int(v)) }",
        "var a [4]int; a[0] = 0; for i, v := range a { i++; println(42%v) }",
        "x := make([]int,2); for _, v := range view(x) { println(42/v) }",
        "x := make([]byte,3); for _, v := range x[1:] { println(42/v) }",
        "x := []byte{1,7,7,8}; for _, v := range x[1:3] { println(42/(v-7)) }",
        "x := []byte{255,255}; for i,v := range x { i=4; println(42/(v-255)) }",
        "x := make([]int,2); for _,v := range x { saved := v; v++; println(42/saved) }",
    ] {
        reject(body, "E107");
    }
    reject(
        "x := [2]uint32{2,2}; for _, v := range x { println(data[v]) }",
        "E104",
    );
    reject(
        "x := make([]int,2); for _,v := range x { println(data[v-1]) }",
        "E104",
    );
    reject(
        "x := []byte{255,255}; for _,v := range x { bad := []byte{v+1} }",
        "E105",
    );
}

#[test]
fn range_skips_empty_storage_and_preserves_runtime_values_after_updates() {
    for body in [
        "var a [0]int; for _,v := range a { println(42/v) }",
        "x := make([]byte,0,2); for _,v := range x { println(42/v) }",
        "x := make([]int,3); for _,v := range x[1:1] { println(42/v) }",
        "x := make([]int,3); for _,v := range x { v++; println(42/v) }",
        "var x [2]int; x[1]=7; for _,v := range x { if v!=0 { println(42/v) } }",
        "x := [3]int{7,7}; for _,v := range x { if v!=7 { println(42/(v-7)) } }",
        "x := []byte{0,7}; for _,v := range x { if v!=0 { println(42/v) } }",
        "x := make([]int,2); change(&mut x); for _,v := range x { if v!=0 { println(42/v) } }",
        "x := make([]int,2); x[0]=7; for _,v := range x { if v!=0 { println(42/v) } }",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}
