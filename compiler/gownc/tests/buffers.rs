use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        "package main
func take(x []byte) {{}}
func read(x &[]byte) int {{ return len(x) }}
func useBoth(x &[]byte, y []byte) {{}}
func main() {{ a := []byte{{1}}; var flag bool; {body} }}"
    )
}

fn reject(body: &str, code: &str) {
    let s = program(body);
    let e = check(&s).expect_err(body);
    assert_eq!(e.code, code, "{body}: {e}");
    assert_eq!(emit_llvm(&s).unwrap_err().to_string(), e.to_string());
}

#[test]
fn moves_require_reinitialization_on_every_path() {
    for body in [
        "b := a; println(len(a) + len(b))",
        "take(a); a[0]++",
        "take(a); read(a)",
        "if flag { take(a) }; println(len(a))",
        "for flag { take(a) }",
        "useBoth(a,a)",
        "take(a); v := a[:]",
        "take(a); a = append(a,1)",
    ] {
        reject(body, "E204");
    }
    for body in [
        "if flag {take(a); a = []byte{} }; read(a)",
        "if flag {take(a); return}; read(a)",
        "for flag { take(a); a = make([]byte, 1) }; read(a)",
        "for flag {take(a); break}; a = []byte{}; read(a)",
        "b := a; a = b; read(a)",
    ] {
        check(&program(body)).unwrap();
    }
}
#[test]
fn views_block_moves_growth_and_writes() {
    for body in [
        "v := a[:]; take(a); read(v)",
        "v := a[:]; a = append(a, 2); println(len(v))",
        "v := a[:]; a[0] = 3; read(v)",
        "v := a[:]; a = []byte{}; read(v)",
        "b := make([]int,1,8); r := &b[0]; b = append(b,2); println(*r)",
    ] {
        reject(body, "E201");
    }
    check(&program("v := a[:]; read(v); a = append(a,2)")).unwrap();
    reject("v := a[:]; v[0]++", "E202");
    reject("v := a[:]; take(*v)", "E205");
    reject("r := &a[0]", "E102");
}

#[test]
fn local_views_cannot_escape() {
    let src = "package main\nfunc bad() []byte { a := []byte{1}; return a[:] }\nfunc main() {}";
    assert_eq!(emit_llvm(src).unwrap_err().code, "E205");
    assert_eq!(
        check(&src.replace("bad() []byte", "bad() &[]byte"))
            .unwrap_err()
            .code,
        "E205"
    );
}

#[test]
fn buffer_types_and_ir() {
    reject("a = []int{1}", "E102");
    reject("a = make([]byte, false)", "E102");
    let ir = emit_llvm(&program("a = append(a,42); read(a)")).unwrap();
    assert!(ir.contains("call %buf @buf.append"));
    assert!(ir.contains("call void @buf.drop"));
    assert!(ir.contains("store i8"));
    assert!(ir.contains("icmp ule i64 %len, %cap"));
    assert!(!emit_llvm("package main\nfunc main() {}")
        .unwrap()
        .contains("@calloc"));
}
