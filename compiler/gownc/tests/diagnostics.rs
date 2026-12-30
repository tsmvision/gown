use gownc::{check, emit_llvm, Diagnostic};

fn rejection(src: &str, code: &str, cause: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(emit_llvm(src).unwrap_err(), d);
    assert_eq!(d.code, code, "{src}: {d}");
    assert!(d.message.contains(cause), "{src}: {d}");
    d
}

#[test]
fn diagnostics_preserve_the_cause_and_related_locations() {
    let d = rejection(
        include_str!("../../../tests/fail/alias.gown"),
        "E201",
        "shared borrow by 'r'",
    );
    assert_eq!(d.span.line, 6);
    assert_eq!(d.related[0].0.line, 5);
    assert_eq!(d.related[1].0.line, 7);
    let d = rejection(
        include_str!("../../../tests/fail/argument.gown"),
        "E201",
        "overlapping arguments",
    );
    assert_eq!((d.related[0].0.column, d.related[1].0.column), (9, 17));
    let d = rejection(
        include_str!("../../../tests/fail/moved.gown"),
        "E204",
        "moved buffer 'a'",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (5, 4));
    assert!(d.help.unwrap().contains("reinitialize"));
    let d = rejection(
        include_str!("../../../tests/fail/escape.gown"),
        "E205",
        "outlive",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (8, 6));
    rejection(
        include_str!("../../../tests/fail/type.gown"),
        "E102",
        "expected 'uint32', got 'bool'",
    );
    rejection(
        include_str!("../../../tests/fail/syntax.gown"),
        "E002",
        "expected ')'",
    );
}

#[test]
fn invalid_dimensions_bytes_and_constant_overflow_stop_compilation() {
    for (body, code, message) in [
        ("var a [2]int; a[-1]++", "E104", "index -1"),
        ("var a [2]int; n := 1; println(a[n+1])", "E104", "length 2"),
        ("a := make([]byte, -1)", "E105", "length -1"),
        (
            "var n int; n--; a := make([]byte, 0, n)",
            "E105",
            "capacity -1",
        ),
        (
            "a := make([]int, 2, 1)",
            "E105",
            "length 2 exceeds capacity 1",
        ),
        (
            "a := make([]int, 0, 1152921504606846976)",
            "E105",
            "capacity 1152921504606846976",
        ),
        ("a := []byte{1, 256}", "E105", "byte value 256"),
        ("a := []byte{0}; a[0] = -1", "E105", "byte value -1"),
        (
            "var a []byte; v := 255; a = append(a,0,v+1)",
            "E105",
            "byte value 256",
        ),
        ("println(9223372036854775807+1)", "E106", "overflows"),
        ("println(-9223372036854775807-1-1)", "E106", "overflows"),
        ("println(2*9223372036854775807)", "E106", "overflows"),
    ] {
        rejection(
            &format!("package main\nfunc main() {{ {body} }}"),
            code,
            message,
        );
    }
}

#[test]
fn known_lengths_survive_moves_aliases_and_joins() {
    for body in [
        "a := []int{1}; b := a; println(b[1])",
        "a := []int{1}; a = append(a,2); v := a[:]; println(v[2])",
        "var a []int; if c { a = []int{1} } else { a = make([]int,1,8) }; println(a[1])",
        "a := []int{1}; r := &a[1]; println(*r)",
        "a := []int{1}; i := 0; p := &mut i; *p++; a[i]++",
        "var b bytes.Buffer; b.WriteString(\"ok\"); b.Reset(); v := b.Bytes(); println(v[0])",
        "println(input[len(input)])",
        "var a []int; println(a[i0])",
    ] {
        let src = format!("package main\nimport \"bytes\"\nfunc test(input &[]int, i0 int, c bool) {{ {body} }}\nfunc main(){{}}");
        rejection(&src, "E104", "index");
    }
}

#[test]
fn unknown_values_keep_runtime_guards_without_false_positives() {
    let src = r#"package main
func set(x &mut int) { *x = 0 }
func load(a &[]int, i int) int { return a[i] }
func f(i int, c bool) {
    var a [2]int
    j := 2
    set(&mut j)
    a[j]++
    x := []int{0}
    if c { x = append(x,1) }
    if c { println(x[1]) }
    for n := 0; n < len(x); n++ { println(x[n]) }
    b := make([]byte, i)
    b[0] = i
    var k uint32 = 10 + 2
    println(k)
    println(-9223372036854775807 - 1)
}
func main() {}"#;
    let ir = emit_llvm(src).unwrap();
    for pattern in [
        "call ptr @buf.at",
        "call void @buf.byte",
        "icmp ult i64",
        "@llvm.trap()",
    ] {
        assert!(ir.contains(pattern));
    }
}

fn with_aggregates(body: &str) -> String {
    format!(
        r#"package main
type Pair struct {{ Start int; End uint32 }}
func clear(n &mut int) {{ *n = 0 }}
func reset(p &mut Pair) {{ p.Start = 0 }}
func sample(i int, flag bool, input &mut [2]int) {{
    var a [2]int
    {body}
}}
func main() {{}}"#
    )
}

#[test]
fn member_values_reach_bounds_and_conversion_checks() {
    let array = include_str!("../../../tests/fail/array-index.gown");
    let d = rejection(array, "E104", "index 2 is out of bounds for length 2");
    assert_eq!((d.span.line, d.span.column), (6, 15));
    let record = include_str!("../../../tests/fail/record-value.gown");
    let d = rejection(record, "E105", "cannot convert -1 to uint32");
    assert_eq!((d.span.line, d.span.column), (8, 10));
    for body in [
        "b := [2]int{2,1}; c := b; b[0] = 1; a[c[0]]++",
        "p := Pair{Start: 2}; q := p; p.Start = 1; a[q.Start]++",
        "p := Pair{End: 4294967295}; p.End++; a[p.End + 2]++",
        "p := Pair{Start: 1}; q := &mut p.Start; *q++; a[p.Start]++",
        "p := Pair{Start: 2}; q := &p; a[q.Start]++",
        "p := Pair{Start: 2}; if flag { p.End = 0 } else { p.End = 1 }; a[p.Start]++",
        "b := [2]int{1,2}; clear(&mut b[0]); a[b[1]]++",
        "b := [2]int{2,1}; if flag { b[1] = i }; a[b[0]]++",
        "var b [65536]int; a[b[65535] - 1]++",
        "input[1] = 2; a[input[1]]++",
        "var b [2]int; if flag { b[i] = 1; b[0] = 0 }; a[b[0]-1]++",
        "b := [2]int{0,2}; k := 1; r := &b[k]; a[*r]++",
    ] {
        rejection(&with_aggregates(body), "E104", "index");
    }
    for body in [
        "p := Pair{Start: -1}; word := uint32(p.Start)",
        "p := Pair{Start: 256}; b := []byte{p.Start}",
        "p := Pair{Start: 2, End: 1}; b := make([]int, p.Start, int(p.End))",
    ] {
        rejection(&with_aggregates(body), "E105", "");
    }
}

#[test]
fn unknown_writes_and_differing_paths_keep_dynamic_checks() {
    for body in [
        "b := [2]int{2,0}; b[i] = 1; a[b[0]]++",
        "b := [2]int{2,0}; clear(&mut b[i]); a[b[0]]++",
        "b := [2]int{2,0}; clear(&mut b[0]); a[b[0]]++",
        "b := [2]int{2,0}; q := &mut b[0]; clear(q); a[b[0]]++",
        "b := [2]int{2,0}; c := b; c[0] = 0; a[c[0]]++",
        "b := [2]int{2,0}; c := &mut b; c[0] = 1; a[b[0]]++",
        "b := [2]int{2,0}; if flag { b[0] = 1 }; a[b[0]]++",
        "var b [2]int; b[0] = i; a[b[0] - 1]++",
        "b := [2]int{2,0}; for flag { b[0] = 0 }; a[b[0]]++",
        "p := Pair{Start: 2}; reset(&mut p); a[p.Start]++",
        "p := Pair{Start: 2}; p = Pair{}; a[p.Start]++",
    ] {
        let ir = emit_llvm(&with_aggregates(body)).unwrap_or_else(|d| panic!("{d}: {body}"));
        assert!(ir.contains("icmp ult i64") && ir.contains("@llvm.trap()"));
    }
    let src =
        with_aggregates("p := Pair{Start: -1}; if flag { p.Start = i }; word := uint32(p.Start)");
    assert!(emit_llvm(&src).unwrap().contains("icmp ule i64"));
}

fn saved_bound_program(body: &str) -> String {
    format!(
        r#"package main
type Pair struct {{ One string; Two string }}
func same(x &[]byte) &[]byte {{ return x }}
func update(x &mut []byte) {{}}
func probe(input []byte, other &[]byte, text &string, flag bool, i int) {{
    {body}
}}
func main() {{}}"#
    )
}

#[test]
fn a_saved_bound_cannot_index_its_unchanged_source() {
    let d = rejection(
        include_str!("../../../tests/fail/saved-length.gown"),
        "E104",
        "index equals the length",
    );
    assert_eq!((d.span.line, d.related[0].0.line), (5, 4));
    for body in [
        "n := len(input); j := n; println(input[j])",
        "n := len(input); r := &n; println(input[*r])",
        "n := len(input); view := input[:]; println(view[n])",
        "view := same(input); n := len(view); println(input[n])",
        "n := len(text); println(text[n])",
        "n := cap(input); println(input[n])",
        "println(input[cap(input)])",
        "n := len(input); input[0] = 42; println(input[n])",
        "var n int; if flag { n = len(input) } else { n = len(input) }; println(input[n])",
        "n := len(input); for flag { n = len(input) }; println(input[n])",
        "n := len(input); if flag { println(i) }; println(input[n])",
    ] {
        rejection(&saved_bound_program(body), "E104", "index equals");
    }
}

#[test]
fn a_saved_bound_does_not_describe_unrelated_or_changed_storage() {
    for body in [
        "n := len(other); println(input[n])",
        "n := len(input); n--; println(input[n])",
        "n := len(input); input = append(input, 42); println(input[n])",
        "n := len(input); input = make([]byte, i); println(input[n])",
        "n := len(input); update(&mut input); println(input[n])",
        "n := len(input); if flag { input = append(input, 42) }; println(input[n])",
        "n := len(input); for flag { n-- }; println(input[n])",
        "n := len(input); if flag { n = len(other) }; println(input[n])",
        "p := Pair{One: \"x\", Two: \"abc\"}; a := &p.One; b := &p.Two; println(b[len(a)])",
    ] {
        let ir = emit_llvm(&saved_bound_program(body)).unwrap_or_else(|d| panic!("{d}: {body}"));
        assert!(ir.contains("call ptr @buf.at"));
    }
}

fn size_program(body: &str) -> String {
    format!(
        r#"package main
import list "slices"
import txt "strings"
import "bytes"

func Clone(src &[]int) []int {{ return []int{{5, 6}} }}
func change(items &mut []int) {{}}
func adjust(n &mut int) {{ *n = 0 }}
func compare(a, b int) int {{ return a - b }}
func probe(data, other []int, input &[]byte, text &string, flag bool, i int) {{
    {body}
}}
func main() {{}}"#
    )
}

#[test]
fn known_clone_bounds_reject_indices_before_emission() {
    let d = rejection(
        include_str!("../../../tests/fail/clone-bounds.gown"),
        "E104",
        "index 2 is out of bounds for length 2",
    );
    assert_eq!((d.span.line, d.span.column), (7, 10));
    for body in [
        r#"a := "λ"; r := &a; b := txt.Clone(r); a = "abc"; println(b[2])"#,
        r#"b := txt.Clone(txt.Clone("λ")); println(b[2])"#,
        "a := make([]int, 2, 8); b := list.Clone(a); a = append(a, 5); println(b[2])",
        "a := []int{1, 2}; b := list.Clone(a); b = append(b, 3); println(a[2])",
        "a := make([]int, 2, 8); b := list.Clone(a); var x [2]int; println(x[cap(b)])",
        "a := []byte{1, 2}; b := bytes.Clone(a[:]); c := b; c[2] = 0",
        r#"var a bytes.Buffer; a.WriteString("λ"); b := bytes.Clone(a.Bytes()); a.Reset(); println(b[2])"#,
        "a := []byte{1, 2}; var b []byte; if flag { b = bytes.Clone(a) } else { b = make([]byte, 2) }; b[2]++",
        "a := []int{1, 2}; list.Sort(&mut a); println(a[2])",
        "a := []int{1, 2}; b := list.Clone(a); list.SortFunc(&mut b, compare); b[2]++",
        "a := []int{1, 2}; list.Reverse(&mut a); println(a[2])",
    ] {
        rejection(&size_program(body), "E104", "index 2 is out of bounds for length 2");
    }
    rejection(
        &size_program("var a []int; b := list.Clone(a); println(b[i])"),
        "E104",
        "empty",
    );
    rejection(
        &size_program("n := len(data); list.Sort(&mut data); println(data[n])"),
        "E104",
        "index equals the length",
    );
}

#[test]
fn clone_bounds_keep_independent_storage_and_dynamic_checks() {
    for body in [
        "a := []int{1}; b := Clone(a); println(b[1])",
        "a := make([]int, 2, 8); b := list.Clone(a); x := make([]byte, 3); println(x[cap(b)])",
        "a := []int{1, 2}; b := list.Clone(a); b = append(b, 3); println(b[2])",
        "a := []byte{1, 2}; b := bytes.Clone(a); a = append(a, 3); println(a[2])",
        "a := []int{1, 2}; b := list.Clone(a); if flag { b = append(b, 3) }; println(b[2])",
        "a := []int{1, 2}; b := list.Clone(a); change(&mut b); println(b[2])",
        "b := bytes.Clone(input); println(b[2])",
        "b := list.Clone(data); println(b[i])",
        "b := list.Clone(data); end := len(b); b = append(b, 4); println(b[end])",
    ] {
        check_dynamic_access(body);
    }
}

fn check_dynamic_access(body: &str) {
    let ir = emit_llvm(&size_program(body)).unwrap_or_else(|d| panic!("{d}: {body}"));
    let (_, probe) = ir.split_once("define internal void @gown.probe(").unwrap();
    assert!(
        probe
            .split_once('}')
            .unwrap()
            .0
            .contains("call ptr @buf.at"),
        "{body}"
    );
}

#[test]
fn a_saved_end_also_excludes_the_same_index_in_a_clone() {
    let d = rejection(
        include_str!("../../../tests/fail/clone-end.gown"),
        "E104",
        "index equals the length",
    );
    assert_eq!((d.span.line, d.span.column), (8, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (6, 9));
    assert!(d.related[0].1.contains("same length"));
    for body in [
        "a := bytes.Clone(input); println(input[len(a)])",
        "a := bytes.Clone(input[:]); b := a[:]; println(b[len(input)])",
        "a := bytes.Clone(input); n := cap(a); println(input[n])",
        "a := list.Clone(data); n := cap(data); a[n] = 7",
        "a := list.Clone(data); list.Sort(&mut a); println(data[len(a)])",
        "a := list.Clone(data); list.Reverse(&mut data); println(a[len(data)])",
        "a := list.Clone(data); n := len(a); data[0]++; println(data[n])",
        "a := list.Clone(data); b := list.Clone(a); println(data[len(b)])",
        "a := list.Clone(data); b := list.Clone(data); println(b[len(a)])",
        "a := list.Clone(data); moved := a; println(moved[len(data)])",
        "var a []int; if flag { a = list.Clone(data) } else { a = list.Clone(data) }; println(a[len(data)])",
        "a := list.Clone(data); for flag { a = list.Clone(data) }; println(a[len(data)])",
        "a := txt.Clone(text); println(a[len(text)])",
        "a := txt.Clone(txt.Clone(text)); n := len(a); println(text[n])",
    ] {
        let d = rejection(&size_program(body), "E104", "index equals");
        assert!(d.related[0].1.contains("same length"), "{body}");
    }
}

#[test]
fn a_clone_does_not_link_unrelated_or_changed_lengths() {
    for body in [
        "a := list.Clone(data); println(other[len(a)])",
        "a := list.Clone(data); b := list.Clone(other); println(a[len(b)])",
        "a := list.Clone(data); n := len(data); a = append(a, 7); println(a[n])",
        "a := list.Clone(data); n := len(a); data = append(data, 7); println(data[n])",
        "a := list.Clone(data); data = make([]int, 0); println(a[len(data)])",
        "a := list.Clone(data); a = make([]int, 0); println(data[len(a)])",
        "a := list.Clone(data); change(&mut a); println(a[len(data)])",
        "a := list.Clone(data); change(&mut data); println(data[len(a)])",
        "a := list.Clone(data); if flag { a = list.Clone(other) }; println(a[len(data)])",
        "a := list.Clone(data); if flag { data = append(data, 7) }; println(data[len(a)])",
        "a := list.Clone(data); for flag { a = append(a, 7) }; println(a[len(data)])",
        "a := list.Clone(data); n := len(a); n--; println(data[n])",
        "a := bytes.Clone(input); b := bytes.Clone(a); a = append(a, 1); println(a[len(b)])",
        r#"a := txt.Clone(text); a = "longer"; println(a[len(text)])"#,
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn make_uses_the_actual_length_operand_including_saved_ends() {
    let d = rejection(
        include_str!("../../../tests/fail/make-end.gown"),
        "E104",
        "index equals the length",
    );
    assert_eq!((d.span.line, d.span.column), (6, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 9));
    for body in [
        "a := make([]int, len(input)); a[len(input)] = 0",
        "a := make([]byte, len(data), 20); view := a[:]; println(view[len(data)])",
        "v := data[:]; a := make([]byte, len(v)); println(data[len(a)])",
        "a := make([]int, len(text)); a[len(text)]++",
        "n := len(input); r := &n; a := make([]byte, *r); println(a[n])",
        "n := len(data); a := make([]int, n); a[0]++; println(a[cap(data)])",
        "a := make([]int, len(data)); b := list.Clone(a); println(b[len(data)])",
        "a := bytes.Clone(input); b := make([]byte, len(a)); println(input[len(b)])",
        "a := make([]int, len(data)); b := make([]int, len(a)); println(b[len(data)])",
        "a := make([]int, len(data)); if flag { a = list.Clone(data) }; println(a[len(data)])",
        "a := make([]int, len(data)); for flag { a = make([]int, len(data)) }; println(a[len(data)])",
        "a := make([]int, cap(data)); println(a[cap(data)])",
        "a := make([]int, cap(data)); println(data[len(a)])",
        "a := make([]int, cap(data)); b := list.Clone(data); println(b[cap(a)])",
        "a := make([]int, cap(data)); b := make([]byte, cap(data)); println(b[len(a)])",
    ] {
        let d = rejection(&size_program(body), "E104", "index");
        assert_eq!(d.related.len(), 1, "{body}");
    }
    // The length link can expire while the numeric capacity remains known.
    rejection(&size_program("a := make([]int, len(data), 5); data = append(data, 1); var x [5]int; println(x[cap(a)])"),
              "E104", "index 5");
}

#[test]
fn make_keeps_capacity_distinct_and_invalidates_stale_sizes() {
    for body in [
        "a := make([]int, cap(data)); println(a[len(data)])",
        "a := make([]byte, cap(input)); b := bytes.Clone(input); println(a[cap(b)])",
        "a := make([]int, len(data), cap(other)); println(a[len(other)])",
        "a := make([]int, len(data)); n := len(data); a = append(a, 9); println(a[n])",
        "a := make([]int, len(data)); data = append(data, 5); println(data[len(a)])",
        "a := make([]int, len(data)); data = make([]int, i); println(data[len(a)])",
        "a := make([]int, len(data)); change(&mut data); println(data[len(a)])",
        "n := len(data); data = append(data, 9); a := make([]int, n); println(data[len(a)])",
        "n := len(data); n++; a := make([]int, n); println(a[len(data)])",
        "a := make([]int, len(data)); if flag { a = make([]int, len(other)) }; println(a[len(data)])",
        "a := make([]int, len(data)); if flag { a = make([]int, cap(data)) }; println(a[len(data)])",
        "a := make([]int, len(data)); for flag { a = append(a, 1) }; println(a[len(data)])",
        "a := make([]int, cap(data)); a = append(a, 1); println(a[cap(data)])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn known_capacity_limits_dynamic_lengths_without_promising_an_element() {
    let d = rejection(
        include_str!("../../../tests/fail/capacity-index.gown"),
        "E104",
        "length cannot exceed capacity 4",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert!(d.help.unwrap().contains("less than the length"));
    for body in [
        "a := make([]int, i, 4); a[5] = 1",
        "a := make([]byte, i, 4); b := a; v := b[:]; println(v[4])",
        "a := make([]int, i, 4); list.Sort(&mut a); a[cap(a)]++",
        "a := make([]int, len(data), 4); data = append(data, 9); println(a[4])",
        "a := make([]int, 2, 4); if flag { a = make([]int, 3, 4) }; println(a[4])",
        "a := make([]int, 1, 4); for flag { a = make([]int, 2, 4) }; println(a[4])",
    ] {
        rejection(&size_program(body), "E104", "capacity 4");
    }
    rejection(
        &size_program("a := make([]byte, i, 0); println(a[i])"),
        "E104",
        "empty",
    );
    rejection(
        &size_program("a := make([]int, 2, 4); println(a[4])"),
        "E104",
        "length 2",
    );
    for body in [
        "a := make([]int, i, 4); println(a[3])",
        "a := make([]int, i, 4); a = append(a, 7); println(a[4])",
        "a := make([]int, i, 4); a = make([]int, 5); println(a[4])",
        "a := make([]int, i, 4); change(&mut a); println(a[4])",
        "a := make([]int, i, 4); if flag { a = make([]int, 5) }; println(a[4])",
        "a := make([]byte, i, 4); for flag { a = append(a, 1) }; println(a[4])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn unknown_integer_lengths_exclude_the_original_operand_and_its_copies() {
    let d = rejection(
        include_str!("../../../tests/fail/make-size.gown"),
        "E104",
        "index equals the length passed to make",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 10));
    assert!(d.related[0].1.contains("allocation"));
    for body in [
        "a := make([]byte, i, i + 5); a[i] = 1",
        "n := i; a := make([]int, n); a[i]++",
        "n := i; a := make([]int, i); view := a[:]; println(view[n])",
        "a := make([]byte, i); n := i; i--; println(a[n])",
        "n := i; a := make([]int, n); n--; println(a[i])",
        "n := i; a := make([]int, n); adjust(&mut i); println(a[n])",
        "r := &i; a := make([]int, *r); println(a[i])",
        "a := make([]byte, i); r := &i; println(a[*r])",
        "a := make([]byte, i); b := a; println(b[i])",
        "a := make([]int, i); list.Sort(&mut a); println(a[i])",
        "a := make([]int, i); b := list.Clone(a); a = append(a, 1); println(b[i])",
        "a := make([]byte, i); b := make([]int, len(a)); println(b[i])",
        "a := make([]int, i); if flag { a = make([]int, i) }; println(a[i])",
        "a := make([]byte, i); for flag { a = bytes.Clone(a) }; println(a[i])",
        "n := i + 1; a := make([]byte, n); println(a[n])",
    ] {
        rejection(
            &size_program(body),
            "E104",
            "index equals the length passed to make",
        );
    }
    rejection(
        &size_program("a := make([]int, i); b := list.Clone(a); i--; println(b[len(a)])"),
        "E104",
        "index equals the length",
    );
}

#[test]
fn integer_length_relations_end_at_changes_to_the_index_or_buffer() {
    for body in [
        "a := make([]byte, i); i--; println(a[i])",
        "a := make([]byte, i); r := &mut i; *r = 0; println(a[i])",
        "a := make([]int, i); adjust(&mut i); println(a[i])",
        "n := i; a := make([]int, i); adjust(&mut i); println(a[i])",
        "n := i; a := make([]int, i); n--; println(a[n])",
        "a := make([]int, i); if flag { i-- }; println(a[i])",
        "a := make([]byte, i); for i > 0 { i--; println(a[i]) }",
        "a := make([]byte, i); a = append(a, 9); println(a[i])",
        "a := make([]int, i); change(&mut a); println(a[i])",
        "a := make([]int, i); if flag { a = append(a, 0) }; println(a[i])",
        "a := make([]int, i); for flag { a = append(a, 0) }; println(a[i])",
        "a := make([]int, i); b := list.Clone(a); b = append(b, 5); println(b[i])",
        "a := make([]int, i); println(a[i-1])",
        "a := make([]byte, i); println(a[len(data)])",
        "a := make([]int, i, i+4); b := make([]int, cap(a)); println(b[i])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn dynamic_capacity_excludes_the_original_capacity_operand() {
    let d = rejection(
        include_str!("../../../tests/fail/make-capacity.gown"),
        "E104",
        "index equals the capacity passed to make",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 10));
    assert!(d.related[0].1.contains("capacity"));
    for body in [
        "a := make([]int, 1, i); a[i]++",
        "c := i; a := make([]byte, len(input), c); a[i] = 255",
        "a := make([]byte, 2, i); c := i; adjust(&mut i); println(a[c])",
        "c := i + 4; a := make([]int, i, c); i--; println(a[c])",
        "a := make([]int, 1, i); b := a; v := b[:]; println(v[i])",
        "r := &i; a := make([]byte, len(data), *r); println(a[i])",
        "a := make([]int, 1, i); list.Reverse(&mut a); println(a[i])",
        "a := make([]byte, 1, i); if flag { a = make([]byte, 2, i) }; println(a[i])",
        "a := make([]byte, 1, i); for flag { a = make([]byte, 2, i) }; println(a[i])",
        "a := make([]int, 1, i); b := make([]byte, 1, cap(a)); println(b[i])",
    ] {
        rejection(
            &size_program(body),
            "E104",
            "index equals the capacity passed to make",
        );
    }
    for body in [
        "a := make([]byte, 1, i); b := make([]int, cap(a)); println(b[i])",
        "a := make([]int, i, i+3); b := list.Clone(a); c := make([]byte, cap(b)); println(c[i])",
        "n := i + 4; a := make([]byte, i, n); adjust(&mut n); println(a[i])",
    ] {
        rejection(
            &size_program(body),
            "E104",
            "index equals the length passed to make",
        );
    }
}

#[test]
fn changed_capacity_arguments_and_grown_buffers_keep_runtime_checks() {
    for body in [
        "a := make([]byte, 2, i); i--; println(a[i])",
        "a := make([]byte, 2, i); r := &mut i; *r = 1; println(a[i])",
        "a := make([]byte, 1, i); adjust(&mut i); println(a[i])",
        "a := make([]byte, 1, i); if flag { i-- }; println(a[i])",
        "a := make([]int, 2, i); a = append(a, 42); println(a[i])",
        "a := make([]int, 1, i); change(&mut a); println(a[i])",
        "a := make([]int, 1, i); if flag { a = make([]int, i+1) }; println(a[i])",
        "a := make([]int, 1, i); for flag { a = append(a, 5) }; println(a[i])",
        "a := make([]int, 1, i); b := make([]byte, cap(a)); println(b[len(a)])",
        "a := make([]int, 1, i); b := list.Clone(a); c := make([]byte, cap(a)); println(c[cap(b)])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn a_buffer_can_use_a_different_owners_bound_as_its_capacity() {
    let d = rejection(
        include_str!("../../../tests/fail/capacity-source.gown"),
        "E104",
        "index equals the buffer capacity",
    );
    assert_eq!((d.span.line, d.span.column), (6, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 11));
    assert!(d.related[0].1.contains("capacity read here"));
    for body in [
        "a := make([]byte, i, cap(data)); a[cap(data)] = 1",
        "a := make([]int, i, len(text)); a[len(text)]++",
        "a := make([]byte, 1, len(data)); println(a[cap(data)])",
        "v := data[:]; a := make([]int, 2, cap(v)); u := a[:]; println(u[cap(data)])",
        "n := len(input); a := make([]int, i, n); b := a; println(b[n])",
        "a := make([]int, len(other), cap(data)); change(&mut other); println(a[cap(data)])",
        "a := make([]int, len(other), cap(data)); change(&mut data); println(a[len(other)])",
        "a := make([]int, 1, len(data)); b := make([]byte, 1, cap(a)); println(b[len(data)])",
        "a := make([]int, 1, cap(data)); b := make([]byte, 1, cap(a)); println(b[cap(data)])",
        "a := make([]int, 1, len(data)); b := list.Clone(data); println(a[cap(b)])",
        "a := make([]int, 1, cap(data)); if flag { a = make([]int, 2, cap(data)) }; println(a[cap(data)])",
        "a := make([]int, 1, cap(data)); for flag { a = make([]int, 2, cap(data)) }; println(a[cap(data)])",
        "a := make([]int, 1, len(data)); b := make([]int, 2, len(data)); println(a[cap(b)])",
    ] {
        rejection(&size_program(body), "E104", "index");
    }
}

#[test]
fn borrowed_capacity_keeps_spare_space_and_invalidates_only_affected_origins() {
    for body in [
        "a := make([]int, i, cap(data)); println(a[len(data)])",
        "a := make([]int, 2, cap(data)); b := list.Clone(data); println(a[cap(b)])",
        "a := make([]int, i, cap(data)); a = append(a, 1); println(a[cap(data)])",
        "a := make([]int, i, cap(data)); change(&mut a); println(a[cap(data)])",
        "a := make([]int, i, cap(data)); change(&mut data); println(a[cap(data)])",
        "a := make([]int, i, len(data)); data = make([]int, 0); println(a[len(data)])",
        "a := make([]int, i, len(data)); a = make([]int, len(data)+1); println(a[len(data)])",
        "a := make([]int, i, len(data)); if flag { a = make([]int, i, cap(data)) }; println(a[len(data)])",
        "a := make([]int, i, cap(data)); for flag { a = append(a, 1) }; println(a[cap(data)])",
        "a := make([]int, i, len(data)); b := make([]int, cap(a)); a = make([]int, 0); println(b[cap(a)])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn positive_offsets_from_a_live_boundary_are_always_invalid() {
    let d = rejection(
        include_str!("../../../tests/fail/offset-end.gown"),
        "E104",
        "adding 2",
    );
    assert_eq!((d.span.line, d.span.column), (6, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 9));
    assert!(d.message.contains("negative on overflow"));
    for body in [
        "data[len(data)+1] = 0",
        "v := data[:]; j := 3 + cap(v); data[j]++",
        "println(input[5 + len(input)])",
        "println(text[len(text)+9223372036854775807])",
        "n := len(data); n++; println(data[n])",
        "n := cap(data); j := 4; println(data[n + j + 3])",
        "v := input[:]; a := bytes.Clone(v); println(a[2+len(input)])",
        "a := make([]int, i, len(input)); println(a[len(input)+1])",
        "n := len(data)+1; if flag { n = 1 + len(data) }; println(data[n])",
    ] {
        rejection(&size_program(body), "E104", "adding");
    }
    for body in [
        "println(input[len(input)+0])",
        "a := make([]int, len(data)+1); println(data[len(a)])",
        "n := len(data)+1; a := make([]int, n); println(a[n])",
        "a := make([]int, len(data)+1); println(a[len(data)+2])",
        "a := make([]int, i, cap(data)+1); println(a[1+cap(data)])",
        "a := make([]int, len(data)+1); b := list.Clone(a); println(b[len(data)+1])",
    ] {
        rejection(&size_program(body), "E104", "index");
    }
}

#[test]
fn shifted_bounds_only_reject_proven_failures() {
    for body in [
        "println(data[len(data)+(-1)])",
        "println(data[len(data)+i])",
        "n := len(data)+1; change(&mut data); println(data[n])",
        "n := len(data)+1; data = append(data, 1); data = append(data, 2); println(data[n])",
        "n := len(data)+1; if flag { n = len(data)-1 }; println(data[n])",
        "n := len(data)+1; for flag { n-- }; println(data[n])",
        "println(other[len(data)+1])",
        "a := make([]int, len(data)+1); println(a[len(data)])",
        "a := make([]int, len(data)+2); println(a[len(data)+1])",
        "a := make([]int, cap(data)+1); println(a[cap(data)])",
        "a := make([]int, cap(data)+1); println(a[len(data)+1])",
        "a := make([]int, len(data)+1); a = append(a, 5); println(a[len(data)+1])",
        "println(data[len(data)+9223372036854775807+9223372036854775807])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn scalar_size_offsets_exclude_indices_after_successful_allocation() {
    let d = rejection(
        include_str!("../../../tests/fail/offset-size.gown"),
        "E104",
        "index adds 1",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 10));
    for body in [
        "a := make([]int, i); a[i+1] = 0",
        "a := make([]byte, 1, i); a[1+i] = 0",
        "a := make([]byte, i); n := 1+i; println(a[n])",
        "a := make([]int, i); n := 1+i; n++; println(a[n])",
        "a := make([]int, i); n := i; i--; println(a[n+2])",
        "a := make([]int, i); v := a[:]; println(v[i+9223372036854775807])",
        "a := make([]int, i+1); b := list.Clone(a); println(b[i+2])",
        "n := i+2; a := make([]int, n); adjust(&mut i); println(a[n+1])",
        "a := make([]byte, i+1); j := i+2; if flag { j = 2+i }; println(a[j])",
        "a := make([]byte, 1, i+1); b := make([]int, cap(a)); println(b[i+2])",
    ] {
        rejection(&size_program(body), "E104", "index adds");
    }
    for body in [
        "a := make([]int, i+1); println(a[i])",
        "a := make([]byte, i+2); println(a[1+i])",
        "a := make([]byte, i); i = 0; println(a[i+1])",
        "a := make([]int, i); adjust(&mut i); println(a[i+1])",
        "a := make([]int, i); a = append(a, 8); a = append(a, 9); println(a[i+1])",
        "a := make([]int, i); println(a[i+9223372036854775807+9223372036854775807])",
        "a := make([]int, i+1); if flag { a = make([]int, i+3) }; println(a[i+2])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn saved_bounds_still_size_independent_allocations_after_source_changes() {
    let d = rejection(
        include_str!("../../../tests/fail/saved-allocation.gown"),
        "E104",
        "index equals the length passed to make",
    );
    assert_eq!((d.span.line, d.span.column), (7, 9));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (5, 9));
    assert!(d.related[0].1.contains("allocation"));
    for body in [
        "n := len(data); a := make([]byte, n); data = make([]int, 0); println(a[n])",
        "n := cap(data); a := make([]int, 1, n); data = append(data, 0); a[n]++",
        "n := len(data); a := make([]int, n); change(&mut data); a[n] = 1",
        "n := cap(data); a := make([]byte, n); moved := data; println(a[n])",
        "n := len(data); a := make([]byte, n); b := a; change(&mut data); println(b[n])",
        "v := data[:]; n := cap(v); a := make([]int, n); change(&mut data); println(a[n])",
        "n := len(data); r := &n; a := make([]byte, *r); change(&mut data); println(a[*r])",
        "n := len(data); m := n; a := make([]int, n); n--; change(&mut data); println(a[m])",
        "n := cap(data); m := n; a := make([]int, n); if flag { change(&mut data) }; println(a[m])",
        "n := len(data); a := make([]int, n); for flag { change(&mut data) }; println(a[n])",
        "n := len(data)+1; a := make([]int, n); change(&mut data); println(a[n])",
        "n := cap(data); a := make([]byte, n+1); change(&mut data); println(a[n+1])",
        "n := len(data); a := make([]int, n); b := list.Clone(a); change(&mut data); println(b[n])",
        "src := make([]int, i); n := len(src); a := make([]int, n); i--; change(&mut src); println(a[n])",
    ] {
        rejection(&size_program(body), "E104", "index");
    }
}

#[test]
fn fresh_source_reads_and_changed_size_copies_keep_runtime_checks() {
    for body in [
        "n := len(data); a := make([]int, n); data = make([]int, 0); println(a[len(data)])",
        "n := cap(data); a := make([]int, n); change(&mut data); println(a[cap(data)])",
        "n := len(data); a := make([]byte, n); change(&mut data); n--; println(a[n])",
        "n := cap(data); a := make([]byte, 1, n); adjust(&mut n); change(&mut data); println(a[n])",
        "n := len(data); a := make([]int, n); change(&mut data); a = append(a, 7); println(a[n])",
        "n := len(data); a := make([]int, n); change(&mut a); change(&mut data); println(a[n])",
        "n := len(data); a := make([]int, n+1); change(&mut data); println(a[n])",
        "n := len(data); a := make([]int, n); if flag { n-- }; change(&mut data); println(a[n])",
        "n := len(data); a := make([]int, n); m := n; m--; change(&mut data); println(a[m])",
        "n := cap(data); a := make([]int, n); change(&mut data); println(a[len(other)])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn incompatible_dynamic_dimensions_cannot_both_be_valid() {
    let d = rejection(
        include_str!("../../../tests/fail/make-order.gown"),
        "E105",
        "exceeds capacity by at least 1",
    );
    assert_eq!((d.span.line, d.span.column), (5, 10));
    assert!(d.help.unwrap().contains("capacity"));
    for body in [
        "a := make([]byte, i + 1, i)",
        "p := &i; a := make([]int, 2 + *p, i + 1)",
        "n := i; a := make([]int, i + 9223372036854775807, n)",
        "n := i + 3; if flag { n = 3 + i }; a := make([]byte, n, i + 1)",
        "n := len(input); a := make([]int, n + 1, len(input))",
        "n := cap(data); a := make([]int, n + 1, len(data))",
        "v := data[:]; a := make([]byte, cap(v) + 2, cap(data) + 1)",
        "b := list.Clone(data); a := make([]int, cap(data) + 1, len(b))",
        "b := list.Clone(data); a := make([]int, len(data) + 1, cap(b))",
        "b := make([]int, i, len(other)); a := make([]byte, cap(b) + 1, len(b))",
        "n := len(data); change(&mut data); a := make([]int, n + 1, n)",
        "n := len(data); m := n; data = append(data, 1); a := make([]int, m + 1, n)",
        "n := len(text); a := make([]byte, n + 1, len(text))",
    ] {
        rejection(&size_program(body), "E105", "exceeds capacity");
    }
}

#[test]
fn possible_dynamic_dimensions_retain_runtime_checks() {
    for body in [
        "a := make([]int, i, i)",
        "a := make([]byte, i + 1, 1 + i)",
        "a := make([]byte, i + 1, i + 2)",
        "a := make([]int, len(data) + 1, cap(data))",
        "a := make([]int, cap(data), len(data))",
        "a := make([]int, len(data) + 1, len(other))",
        "n := len(data); change(&mut data); a := make([]int, n + 1, len(data))",
        "n := i; adjust(&mut i); a := make([]byte, n + 1, i)",
        "n := i; if flag { n = i + 2 }; a := make([]byte, i + 1, n)",
        "n := i; for flag { n++ }; a := make([]int, i + 1, n)",
        "n := i + 9223372036854775807; a := make([]int, n+9223372036854775807, i)",
    ] {
        let ir = emit_llvm(&size_program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
        assert!(ir.contains("call %buf @buf.make"), "{body}");
    }
}

#[test]
fn nonnegative_bounds_and_offsets_must_fit_known_allocation_limits() {
    let d = rejection(
        include_str!("../../../tests/fail/make-offset.gown"),
        "E105",
        "length cannot fit within 4 elements",
    );
    assert_eq!((d.span.line, d.span.column), (5, 10));
    assert_eq!((d.related[0].0.line, d.related[0].0.column), (4, 10));
    assert!(d.related[0].1.contains("at least zero"));
    for body in [
        "a := make([]int, 4+len(input), 3)",
        "a := make([]int, cap(data)+1, 0)",
        "v := data[:]; n := cap(v); a := make([]byte, n+4+1, 4)",
        "n := len(text); a := make([]int, n+9223372036854775807)",
        "a := make([]int, len(other)+1152921504606846976, i)",
        "limit := 2; a := make([]byte, 3+len(data), limit)",
    ] {
        rejection(&size_program(body), "E105", "length cannot fit");
    }
    rejection(
        &size_program("a := make([]int, 1, cap(input)+1152921504606846976)"),
        "E105",
        "capacity cannot fit",
    );
    for body in [
        "a := make([]int, i+5, 4)",
        "a := make([]int, len(data)+5, 5)",
        "a := make([]int, 1, len(other)+1152921504606846975)",
        "n := len(input); adjust(&mut n); a := make([]int, n+5, 4)",
        "n := len(data); if flag { n = -1 }; a := make([]int, n+5, 4)",
        "n := len(data)+9223372036854775807; a := make([]int, n+9223372036854775807, 4)",
    ] {
        emit_llvm(&size_program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
}

#[test]
fn reduced_dimensions_reject_the_end_and_larger_indices() {
    let d = rejection(
        include_str!("../../../tests/fail/reduced-size.gown"),
        "E104",
        "equals the length passed to make",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!(d.related[0].0.line, 4);
    for body in [
        "a := make([]int, i-1); println(a[i])",
        "a := make([]byte, i-2); a[i-1] = 1",
        "a := make([]byte, 0, i-1); println(a[i-1])",
        "a := make([]byte, i+(-1)); a[i-1] = 1",
        "n := i-2; a := make([]byte, n); m := i-1; adjust(&mut i); println(a[m])",
        "a := make([]int, i-1); k := i-1; if flag { k = i+(-1) }; println(a[k])",
        "a := make([]int, i-1); b := list.Clone(a); println(b[i-1])",
        "a := make([]int, len(data)-1); println(a[len(data)-1])",
        "v := data[:]; a := make([]byte, cap(v)-2); println(a[cap(data)-1])",
        "a := make([]byte, i); a[i-1+1] = 7",
    ] {
        rejection(&size_program(body), "E104", "index");
    }
    let d = rejection(
        include_str!("../../../tests/fail/reduced-capacity.gown"),
        "E105",
        "exceeds capacity",
    );
    assert_eq!((d.span.line, d.span.column), (4, 10));
    for body in [
        "a := make([]byte, i-1, i-2)",
        "a := make([]int, i, i+(-1))",
        "a := make([]int, i-(-1), i)",
        "a := make([]int, len(input), len(input)-1)",
        "a := make([]int, cap(data)-1, len(data)-2)",
    ] {
        rejection(&size_program(body), "E105", "exceeds capacity");
    }
}

#[test]
fn reduced_bounds_keep_possible_indices_and_wrapping_inputs_dynamic() {
    for body in [
        "a := make([]int, i-1); println(a[i-2])",
        "a := make([]byte, i-1, i); println(a[i-2])",
        "a := make([]int, i-1); a = append(a, 7); println(a[i-1])",
        "a := make([]int, i-1); adjust(&mut i); println(a[i])",
        "a := make([]int, i-1); if flag { i = 0 }; println(a[i])",
        "a := make([]int, i-1); for flag { i-- }; println(a[i])",
        "a := make([]int, len(data)-1); println(data[len(a)])",
        "a := make([]int, len(data)-1); println(a[len(data)-2])",
        "a := make([]int, len(other)-1); println(a[len(data)-1])",
        "a := make([]int, 5-i); println(a[i])",
        "a := make([]int, i-9223372036854775807); println(a[i+9223372036854775807])",
        "a := make([]int, i); println(a[i-(-9223372036854775807-1)])",
        "a := make([]int, i-9223372036854775807); n := i+9223372036854775807; adjust(&mut i); println(a[n])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn exact_width_changes_preserve_size_and_end_relations() {
    let d = rejection(
        include_str!("../../../tests/fail/wide-size.gown"),
        "E104",
        "length passed to make",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!(d.related[0].0.line, 4);
    let d = rejection(
        include_str!("../../../tests/fail/narrow-end.gown"),
        "E104",
        "equals the length",
    );
    assert_eq!((d.span.line, d.span.column), (5, 9));
    assert_eq!(d.related[0].0.line, 4);
    for body in [
        "w := uint32(i); a := make([]int, i); println(a[w])",
        "w := uint32(i); a := make([]byte, int64(w)); a[i] = 0",
        "w := uint32(i); a := make([]int, int(w)-1); println(a[w])",
        "w := uint32(i); a := make([]int, 1, int(w)); v := a[:]; println(v[w])",
        "w := uint32(i); a := make([]int, int(w)); adjust(&mut i); println(a[w])",
        "n := uint32(len(data)); v := data[:]; println(v[n])",
        "n := uint32(cap(input)); println(input[n])",
        "b := list.Clone(data); n := uint32(len(b)); println(data[n])",
        "n := uint32(len(data)); a := make([]byte, int(n)); change(&mut data); println(a[n])",
    ] {
        rejection(&size_program(body), "E104", "index");
    }
    rejection(
        &size_program("n := uint32(i); a := make([]int, i+1, int(n))"),
        "E105",
        "exceeds capacity",
    );
}

#[test]
fn changed_unsigned_values_and_wrapping_operations_keep_dynamic_guards() {
    for body in [
        "w := uint32(i); a := make([]int, i); w--; println(a[w])",
        "w := uint32(i); a := make([]int, int(w)+1); println(a[w])",
        "w := uint32(i); a := make([]int, int(w)); if flag { w = 0 }; println(a[w])",
        "w := uint32(i); a := make([]int, int(w)); adjust(&mut i); println(a[i])",
        "w := uint32(i); a := make([]int, int(w)); println(a[w+1])",
        "w := uint32(len(data)); data = append(data, 1); println(data[w])",
        "w := uint32(len(other)); println(data[w])",
    ] {
        check_dynamic_access(body);
    }
}

#[test]
fn offsets_from_other_buffers_can_exceed_an_independent_target_limit() {
    for (src, kind, column) in [
        (
            include_str!("../../../tests/fail/offset-array.gown"),
            "length 4",
            15,
        ),
        (
            include_str!("../../../tests/fail/bound-limit.gown"),
            "capacity 4",
            9,
        ),
    ] {
        let d = rejection(src, "E104", kind);
        assert_eq!((d.span.line, d.span.column), (6, column));
        assert_eq!((d.related[0].0.line, d.related[0].0.column), (5, 11));
        assert!(d.help.unwrap().contains("target length"));
    }
    for body in [
        "var a [3]uint32; a[3 + len(input)] = 0",
        "a := make([]int, 2, 9); a[cap(data)+2]++",
        "a := make([]byte, i, 4); v := a[:]; println(v[len(text)+4])",
        "a := \"λ\"; println(a[len(data)+2])",
        "a := []int{1}; n := len(input); p := &a[n+1]; println(*p)",
        "a := []int{1}; println(a[int(uint32(len(input)))+1])",
        "a := []byte{1,2}; println(a[cap(data)+9223372036854775807])",
    ] {
        rejection(&size_program(body), "E104", "index adds");
    }
    for body in [
        "var a [2]int; println(a[len(input)+1])",
        "a := make([]byte, i, 4); a[cap(data)+3] = 1",
        "a := []int{1}; println(a[len(input)-1])",
        "a := []int{1}; println(a[i+1])",
        "a := []int{1}; v := a[:]; println(v[len(data)+9223372036854775807+9223372036854775807])",
        "a := []int{1}; n := len(data); if flag { n = -1 }; println(a[n+1])",
        "a := []int{1}; a = append(a, 2); println(a[len(input)+1])",
    ] {
        emit_llvm(&size_program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
}
