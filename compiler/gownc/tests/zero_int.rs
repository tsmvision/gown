use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        "package main
import \"slices\"
func fill(p &mut int) {{ *p = 7 }}
func set(a &mut []int) {{ a[0] = 7 }}
func tail(a &[]int) &[]int {{ return a[1:] }}
func run(n int, flag bool) {{
    data := make([]int, 4, 8)
    {body}
}}
func main() {{}}"
    )
}

fn reject(body: &str, code: &str) {
    let src = program(body);
    let err = check(&src).expect_err(body);
    assert_eq!(err.code, code, "{body}: {err}");
    assert_eq!(err.to_string(), emit_llvm(&src).unwrap_err().to_string());
}

#[test]
fn all_successful_reads_of_a_fresh_allocation_return_zero() {
    for body in [
        "println(42/data[n])",
        "println(42%data[2])",
        "x := make([]int,n); println(42/x[0])",
        "x := make([]int,1152921504606846975); println(42/x[1152921504606846974])",
        "x := data; println(42/x[0])",
        "r := &data[2]; println(42 / *r)",
        "v := data[n:]; println(42 / v[0])",
        "v := tail(data); println(42/v[0])",
        "r := &mut data[n]; println(42 / *r)",
        "v := &mut data[1:]; w := &mut v[n:]; println(42/w[0])",
        "x := slices.Clone(data[n:]); fill(&mut data[0]); println(42/x[0])",
        "x := slices.Clone(data); x[0] = 7; println(42/data[0])",
        "saved := data[0]; data[0] = 1; println(42/saved)",
        "if flag { data = make([]int, n) }; println(42/data[1])",
        "slices.Sort(&mut data); slices.Reverse(&mut data[1:]); println(42/data[0])",
    ] {
        reject(body, "E107");
    }
    reject("println(data[data[0]-1])", "E104");
    reject("println(1/data[4])", "E104");
    reject("x := make([]byte, data[0] - 1)", "E105");
    let ir = emit_llvm(&program(
        "x := make([]int,1152921504606846975); println(x[0])",
    ))
    .unwrap();
    assert!(ir.len() < 1_000_000);
}

#[test]
fn writes_through_elements_and_views_preserve_descriptor_bounds_only() {
    for edit in [
        "data[1] = 7",
        "data[n] = 7",
        "if flag { data[1] = 7 }",
        "for n > 0 { data[1] = n; n-- }",
        "r := &mut data[1]; *r++",
        "r := &mut data[1]; fill(r)",
        "fill(&mut data[1])",
        "v := &mut data[1:]; v[0] = 7; println(42/v[0])",
        "v := &mut data[1:]; fill(&mut v[0]); println(42/v[0])",
        "v := &mut data[1:]; w := &mut v[:1]; fill(&mut w[0]); println(42/v[0])",
        "set(&mut data[1:])",
        "v := &mut data[1:]; v[0]++",
        "x := []int{7,7,7,7}; copy(&mut data,x)",
    ] {
        let src = program(&format!("{edit}; println(42/data[1])"));
        emit_llvm(&src).unwrap_or_else(|d| panic!("{edit}: {d}"));
        reject(&format!("{edit}; println(data[4])"), "E104");
    }
    for body in [
        "data=append(data,7); println(42/data[4])",
        "data=[]int{7}; println(42/data[0])",
        "set(&mut data); println(42/data[0])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn known_updates_are_sparse_relative_and_independent() {
    for body in [
        "x := []int{42,0,7}; println(1/x[1])",
        "x := []int{42,n,7}; println(1/(x[2]-7))",
        "x := []int{1,2}; r := &x[1]; println(1/(*r-2))",
        "data[1]=7; println(1/data[3])",
        "data[1]=n; println(1/data[0])",
        "data[1]=7; data[1]--; println(1/(data[1]-6))",
        "data[1]=7; r := &mut data[1]; *r++; println(1/(data[1]-8))",
        "data[1]=7; saved := data[1]; data[1]=8; println(1/(saved-7))",
        "p := &mut data[1:]; q := &mut p[1:]; q[0]=7; println(1/(data[2]-7))",
        "p := &mut data[1:]; q := &mut p[1:]; q[0]=7; println(1/(p[1]-7))",
        "p := &mut data[1:]; q := &mut p[1:]; q[0]=7; println(1/data[1])",
        "x := make([]int,n); x[0]=7; println(1/(x[0]-7))",
        "x := make([]int,1152921504606846975); x[1152921504606846974]=7; println(1/x[1])",
        "x := []int{0,7,7,0}; for _,v := range x[1:3] { println(1/(v-7)) }",
        "x := []int{7,8}; y := slices.Clone(x[1:]); x[1]=9; println(1/(y[0]-8))",
        "x := []int{7,8}; y := slices.Clone(x); y[0]=9; println(1/(x[0]-7))",
        "x := []int{7,8}; y := make([]int,1); copy(&mut y,x[1:]); x[1]=9; println(1/(y[0]-8))",
        "x := []int{7,8}; y := x; println(1/(y[1]-8))",
        "if flag { data[0]=7 } else { data[0]=7 }; println(1/(data[0]-7))",
    ] {
        reject(body, "E107");
    }
    reject("x := []int{4}; println(data[x[0]])", "E104");
    reject("x := []int{256}; y := []byte{x[0]}", "E105");
    reject("x := []int{-1}; y := make([]int,x[0])", "E105");
    reject("x := []int{4294967296}; y := uint32(x[0])", "E105");
}

#[test]
fn reordering_and_unknown_stores_cannot_reuse_a_previous_value() {
    for body in [
        "x := []int{0,7}; slices.Reverse(&mut x); println(1/x[0])",
        "x := []int{0,-7}; slices.Sort(&mut x); println(1/x[0])",
        "x := []int{0,-7}; slices.Sort(&mut x[:]); println(1/x[0])",
        "x := []int{0,7}; v := &mut x[:]; slices.Reverse(v); println(1/v[0])",
        "x := []int{0,7}; x[n]=1; println(1/x[0])",
        "x := []int{0,7}; v := &mut x[n:]; v[0]=1; println(1/x[0])",
        "x := []int{0,7}; fill(&mut x[0]); println(1/x[0])",
        "x := []int{0,7}; if flag { x[0]=7 }; println(1/x[0])",
        "x := []int{0,7}; for n>0 { x[0]=1; n-- }; println(1/x[0])",
        "x := []int{0,7}; v := &mut x[1:]; v[0]=0; println(1/(x[1]-7))",
        "x := []int{0,7}; y := []int{7}; copy(&mut x,y); println(1/x[0])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn appending_preserves_the_prefix_and_overwrites_every_new_position() {
    for body in [
        "data=append(data,7); println(1/data[3])",
        "data=append(data,7); println(1/(data[4]-7))",
        "x := []int{7,9}; x=append(x,1); println(1/(x[1]-9))",
        "x := []int{7,9}; x=append(x,x[1],x[0]); println(1/(x[3]-7))",
        "x := []int{7,9}; x=append(x,x[1],x[0]); println(1/(x[2]-9))",
        "x := []int{7,9}; x=append(x,n); println(1/(x[0]-7))",
        "x := []int{7,9}; y:=append(slices.Clone(x[:1]),4); println(1/(y[1]-4))",
        "x := []int{6,7,9}; y:=append(slices.Clone(x[1:2]),4); println(1/(x[2]-9))",
        "x := []int{6,7,9}; y:=append(slices.Clone(x[1:2]),4); println(1/(y[0]-7))",
        "x := []int{7,9}; y:=make([]int,1,3); copy(&mut y,x); y=append(y,4); println(1/(y[1]-4))",
        "x := make([]int,n); x=append(x,0); println(1/x[0])",
        "x := make([]int,1152921504606846974,1152921504606846975); x=append(x,17); println(1/(x[1152921504606846974]-17))",
        "var x []int; x=append(x,7,7,7); for _,v:=range x { println(1/(v-7)) }",
    ] {
        reject(body, "E107");
    }
    reject("data=append(data,5); println(data[data[4]])", "E104");
    reject("data=append(data,-1); y := uint32(data[4])", "E105");
}

#[test]
fn append_cannot_expose_values_outside_a_snapshot() {
    for body in [
        "x:=[]int{1,0}; y:=append(slices.Clone(x[:1]),7); println(1/y[1])",
        "x:=[]int{1,0}; y:=append(slices.Clone(x[:1]),n); println(1/y[1])",
        "x:=[]int{7,7,0}; y:=append(slices.Clone(x[1:2]),7); println(1/y[1])",
        "x:=[]int{7,0}; y:=make([]int,1,3); copy(&mut y,x); y=append(y,7); println(1/y[1])",
        "x:=make([]int,n); x=append(x,7); println(1/x[0])",
        "data=append(data,n); println(1/data[4])",
        "if flag { data=append(data,7) } else { data=append(data,0) }; println(1/data[4])",
        "x:=[]int{0}; for n>0 { x=append(x,1); n-- }; println(1/x[len(x)-1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn joins_keep_only_agreeing_positions_relative_to_each_view() {
    for body in [
        "if flag { data[0]=7 }; println(1/data[1])",
        "if flag { data[0]=n } else { data[0]=1 }; println(1/data[1])",
        "if flag { data[0]=n; data[1]=9 } else { data[1]=9 }; println(1/(data[1]-9))",
        "x:=[]int{1,0,4}; if flag { x[0]=3 }; println(1/x[1])",
        "x:=[]int{1,0,4}; if flag { x[0]=3 }; println(1/(slices.Index(x[1:],4)-1))",
        "x:=[]int{7,9,1,7,9,2}; a:=slices.Clone(x[:3]); if flag { a=slices.Clone(x[3:]) }; println(1/(a[1]-9))",
        "v:=&mut data[1:]; if flag { v[1]=7 }; println(1/v[0])",
        "v:=&mut data[1:]; if flag { v[1]=7 }; println(1/data[1])",
        "a:=make([]int,1152921504606846975); if flag { a[1152921504606846974]=7 }; println(1/a[7])",
        "for n>0 { data[0]=n; n-- }; println(1/data[3])",
        "for n>0 { data[0]=n; if flag { break }; n-- }; println(1/data[3])",
        "for n>0 { data[0]=n; n-- }; for _,v:=range data[1:] { println(1/v) }",
    ] {
        reject(body, "E107");
    }
    reject(
        "x:=[]int{4,7}; if flag { x[1]=9 }; println(data[x[0]])",
        "E104",
    );
    reject(
        "x:=[]int{256,7}; if flag { x[1]=9 }; y:=[]byte{x[0]}",
        "E105",
    );
}

#[test]
fn joins_discard_disagreeing_positions_and_converge_on_shifting_loops() {
    for body in [
        "if flag { data[0]=7 }; println(1/data[0])",
        "if flag { data[n]=7 }; println(1/data[0])",
        "if flag { data[0]=n }; println(1/data[0])",
        "if flag { set(&mut data) }; println(1/data[0])",
        "x:=[]int{0,7,0,9}; a:=slices.Clone(x[:2]); if flag { a=slices.Clone(x[2:]) }; println(1/(a[1]-7))",
        "x:=[]int{1,0,7,2}; a:=slices.Clone(x[1:3]); if flag { a=slices.Clone(x[2:]) }; println(1/a[0])",
        "a:=make([]int,1000000000); a[999999999]=1; for n>0 { a=append(slices.Clone(a[1:]),0); n-- }; println(1/a[1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn exclusive_scalar_calls_preserve_neighbors_and_use_the_captured_position() {
    for body in [
        "fill(&mut data[1]); println(1/data[0])",
        "data[2]=9; fill(&mut data[1]); println(1/(data[2]-9))",
        "v:=&mut data[1:]; fill(&mut v[1]); println(1/data[1])",
        "v:=&mut data[1:]; w:=&mut v[1:]; fill(&mut w[0]); println(1/v[0])",
        "v:=&mut data[1:]; w:=&mut v[1:]; fill(&mut w[0]); println(1/data[3])",
        "p:=&mut data[1]; fill(p); println(1/data[2])",
        "i:=1; p:=&mut data[i]; if flag { i=0 }; fill(p); println(1/data[0])",
        "i:=1; p:=&mut data[i]; if flag { i=0 }; *p=7; println(1/(data[1]-7))",
        "i:=1; r:=&data[i]; if flag { i=0 }; println(1/ *r)",
        "if flag { fill(&mut data[0]) } else { fill(&mut data[1]) }; println(1/data[2])",
        "for n>0 { fill(&mut data[1]); n-- }; println(1/data[0])",
    ] {
        reject(body, "E107");
    }
    reject(
        "data[0]=4; fill(&mut data[1]); println(data[data[0]])",
        "E104",
    );
    reject(
        "data[0]=256; fill(&mut data[1]); y:=[]byte{data[0]}",
        "E105",
    );
}

#[test]
fn exclusive_calls_discard_the_target_value_on_every_alias_path() {
    for body in [
        "i:=1; p:=&mut data[i]; if flag { i=0 }; fill(p); println(1/data[1])",
        "p:=&mut data[n]; fill(p); println(1/data[1])",
        "v:=&mut data[1:]; w:=&mut v[1:]; fill(&mut w[0]); println(1/data[2])",
        "v:=&mut data[1:]; w:=&mut v[1:]; fill(&mut w[0]); println(1/v[1])",
        "v:=&mut data[n:]; fill(&mut v[0]); println(1/data[1])",
        "v:=&mut data[1:]; fill(&mut v[n]); println(1/data[1])",
        "v:=&mut data[1:]; set(v); println(1/data[1])",
        "if flag { fill(&mut data[0]) } else { fill(&mut data[1]) }; println(1/data[1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn reverse_reflects_overrides_in_each_containing_view() {
    let src = include_str!("../../../tests/fail/reverse-zero.gown");
    let d = check(src).unwrap_err();
    assert_eq!(d, emit_llvm(src).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 9));
    emit_llvm(&src.replace("values[4]", "values[2]")).unwrap();
    for body in [
        "x := []int{0,7}; slices.Reverse(&mut x); println(1/x[1])",
        "x := []int{1,0,7,4}; v := &mut x[1:]; slices.Reverse(v); println(1/v[2])",
        "data[0]=8; slices.Reverse(&mut data[1:3]); println(1/data[3])",
        "data[2]=9; v := &mut data[1:]; w := &mut v[1:]; slices.Reverse(w); println(1/v[1])",
        "data[2]=9; v := &mut data[1:]; w := &mut v[1:]; slices.Reverse(w); println(1/data[2])",
        "data[2]=9; slices.Reverse(&mut data[n:n]); println(1/data[0])",
        "data[2]=9; slices.Reverse(&mut data[n:n+1]); println(1/data[0])",
        "data[2]=n; slices.Reverse(&mut data); println(1/data[2])",
        "x := make([]int,1152921504606846975); x[0]=n; slices.Reverse(&mut x); println(1/x[0])",
    ] {
        reject(body, "E107");
    }
    for body in [
        "data[2]=n; slices.Reverse(&mut data); println(1/data[1])",
        "data[2]=9; slices.Reverse(&mut data[n:]); println(1/data[1])",
        "data[2]=9; slices.Reverse(&mut data); slices.Reverse(&mut data); println(1/data[2])",
        "x := []int{0,7,9}; v := slices.Clone(x[1:]); slices.Reverse(&mut v); println(1/v[0])",
        "x := make([]int,1152921504606846975); x[0]=n; slices.Reverse(&mut x); println(1/x[1152921504606846974])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn natural_sort_orders_known_words_and_implicit_zeros_without_densifying() {
    let src = include_str!("../../../tests/fail/sort-zero.gown");
    let d = check(src).unwrap_err();
    assert_eq!(d, emit_llvm(src).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 9));
    emit_llvm(&src.replace("values[3]", "values[4]")).unwrap();
    for body in [
        "x := []int{7,-1,0,4}; slices.Sort(&mut x); println(1/x[1])",
        "x := []int{4,-7,4,2}; slices.Sort(&mut x); println(1/(x[1]-2))",
        "x := []int{9,8,0,-7}; v := &mut x[1:]; slices.Sort(v); println(1/v[1])",
        "x := []int{9,8,0,-7}; v := slices.Clone(x[1:]); slices.Sort(&mut v); println(1/v[1])",
        "x := []int{9,8,0,-7}; v := slices.Clone(x[1:]); slices.Sort(&mut v); println(1/x[2])",
        "x := []int{7,-3,6,0}; slices.Sort(&mut x); i,_ := slices.BinarySearch(x,6); println(1/(i-2))",
        "data[0]=7; data[3]=-4; slices.Sort(&mut data); println(1/data[1])",
        "data[0]=7; data[3]=-4; slices.Sort(&mut data); println(1/(data[3]-7))",
        "x := make([]int,1152921504606846975); x[0]=9; x[6]=-1; slices.Sort(&mut x); println(1/(x[1152921504606846974]-9))",
        "x := make([]int,1152921504606846975); x[0]=9; x[6]=-1; slices.Sort(&mut x); println(1/x[6])",
    ] {
        reject(body, "E107");
    }
    for body in [
        "data[0]=7; data[3]=-4; slices.Sort(&mut data); println(1/data[0]); println(1/data[3])",
        "x := []int{1,0,7}; slices.Sort(&mut x); println(1/x[1])",
        "data[1]=n; slices.Sort(&mut data); println(1/data[0])",
        "data[1]=n; slices.Sort(&mut data); println(1/data[3])",
        "data[0]=7; slices.Sort(&mut data[n:]); println(1/data[3])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn uncertain_order_discards_only_positions_in_the_permuted_view() {
    for sort in [
        "slices.Sort(&mut data[1:3])",
        "slices.SortFunc(&mut data[1:3], func(a,b int) int { return b-a })",
        "slices.SortStableFunc(&mut data[1:3], func(a,b int) int { return b-a })",
    ] {
        let prelude = format!("data[2]=n; {sort}");
        for i in [0, 3] {
            reject(&format!("{prelude}; println(1/data[{i}])"), "E107");
        }
        for i in [1, 2] {
            let src = program(&format!("{prelude}; println(1/data[{i}])"));
            emit_llvm(&src).unwrap_or_else(|d| panic!("{src}: {d}"));
        }
    }
    for name in ["SortFunc", "SortStableFunc"] {
        let src = program(&format!(
            "x := []int{{0,7}}; slices.{name}(&mut x, func(a,b int) int {{ return b-a }}); println(1/x[0])"
        ));
        emit_llvm(&src).unwrap();
    }
}
