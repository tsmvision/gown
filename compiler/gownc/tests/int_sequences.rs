use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        r#"package main
import list "slices"
func run(n int, flag bool, input &[]int) {{
    x := []int{{4, -1, 0, 4, -3, 0}}
    {body}
}}
func main() {{}}"#
    )
}

fn verify(expr: &str, expected: i64) {
    let src = |adjustment| {
        program(&format!(
            "v := {expr}; println(1 / (v - ({expected}) + {adjustment}))"
        ))
    };
    let error = check(&src(0)).expect_err(expr);
    assert_eq!(error.code, "E107", "{expr}: {error}");
    assert_eq!(error, emit_llvm(&src(0)).unwrap_err());
    assert_eq!(error.related.len(), 1, "{expr}: {error}");
    assert!(
        error.related[0].1.contains(&format!("returns {expected}")),
        "{expr}: {error}"
    );
    emit_llvm(&src(1)).unwrap_or_else(|d| panic!("{expr}: {d}"));
}

#[test]
fn integer_operations_use_signed_values_and_view_relative_positions() {
    for (expr, expected) in [
        ("list.Index(x,4)", 0),
        ("list.Index(x[1:],4)", 2),
        ("list.Index(x[1:4],0)", 1),
        ("list.Index(x[1:3],4)", -1),
        ("list.Index(x[:0],n)", -1),
        ("list.IndexFunc(x[:0],func(v int) bool { return true })", -1),
        ("list.Min(x)", -3),
        ("list.Min(x[1:4])", -1),
        ("list.Max(x[1:3])", 0),
        ("list.Max(x)", 4),
        ("list.Index(x,list.Min(x))", 4),
        ("list.Index(x,list.Max(x))", 0),
    ] {
        verify(expr, expected);
    }
}

#[test]
fn known_prefixes_and_sparse_zero_fills_need_no_linear_scan() {
    for body in [
        "a:=[]int{7,n,7}; println(1/list.Index(a,7))",
        "a:=make([]int,n); println(1/(list.Index(a,1)+1))",
        "a:=make([]int,n); println(1/list.Max(a))",
        "a:=make([]int,1152921504606846975); a[1152921504606846974]=9; println(1/(list.Index(a,9)-1152921504606846974))",
        "a:=make([]int,1152921504606846975); a[0]=9; println(1/(list.Index(a,0)-1))",
        "a:=make([]int,1152921504606846975); a[0]=9; println(1/list.Min(a))",
        "a:=make([]int,1152921504606846975); a[0]=-9; println(1/list.Max(a))",
        "v:=&mut x[1:]; v[0]=8; println(1/(list.Max(x)-8))",
        "a:=list.Clone(x[1:3]); a=append(a,8); println(1/(list.Index(a,8)-2))",
        "a:=make([]int,2); copy(&mut a,x[1:]); println(1/(list.Index(a,4)+1))",
        "a:=[]int{9223372036854775807,-9223372036854775807}; println(1/(list.Min(a)+9223372036854775807))",
    ] {
        let src = program(body);
        let error = check(&src).expect_err(body);
        assert_eq!(error.code, "E107", "{body}: {error}");
        assert_eq!(error,emit_llvm(&src).unwrap_err());
    }
}

#[test]
fn unknown_positions_values_and_callbacks_allow_valid_outcomes() {
    for body in [
        "a:=[]int{n,7}; println(1/(list.Index(a,7)-1))",
        "a:=[]int{n,7}; println(1/(list.Min(a)-7))",
        "a:=[]int{n,7}; println(1/(list.Max(a)-7))",
        "a:=make([]int,n); println(1/list.Index(a,0))",
        "println(1/list.Index(x,n))",
        "println(1/list.Max(input))",
        "println(1/list.IndexFunc(x,func(v int) bool { return v == -1 }))",
        "println(1/list.MinFunc(x,func(a,b int) int { return b-a }))",
        "if flag { x[0]=0 }; println(1/list.Index(x,4))",
        "list.Reverse(&mut x); println(1/list.Index(x,4))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn negative_minimum_is_distinct_from_a_failed_search() {
    for (expr, expected) in [
        ("list.Min(x[1:3])", "slices.Min returns -1"),
        (
            "list.Index(x,8)",
            "slices.Index returns -1 because the search found no match",
        ),
    ] {
        let src = program(&format!("p := {expr}; x[2]=8; println(x[p])"));
        let error = check(&src).unwrap_err();
        assert_eq!(error, emit_llvm(&src).unwrap_err());
        assert_eq!(error.code, "E104");
        assert_eq!(error.related[0].0.line, 5);
        assert_eq!(error.related[0].1, expected);
    }
}
