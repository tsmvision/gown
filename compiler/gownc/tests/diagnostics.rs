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
