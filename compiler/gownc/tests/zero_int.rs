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
