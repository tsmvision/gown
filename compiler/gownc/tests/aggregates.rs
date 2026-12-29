use gownc::{check, emit_llvm};

const PREFIX: &str = "package main
type Pair struct { X, Y int }
type Other struct { X, Y int }
func touch(a,b &mut int) { *a++; *b++ }
func (p &mut Pair) Inc() { p.X++ }
func (p &Pair) Read() int { return p.X }
";

fn program(body: &str) -> String {
    format!("{PREFIX}func main() {{ var p Pair; var a [2]int; var i int; var flag bool; {body} }}")
}
fn reject(body: &str, code: &str) {
    let s = program(body);
    let d = check(&s).expect_err(body);
    assert_eq!(d.code, code, "{body}: {d}");
    assert_eq!(emit_llvm(&s).unwrap_err().to_string(), d.to_string());
}
#[test]
fn independent_fields() {
    for body in [
        "touch(&mut p.X, &mut p.Y)",
        "r := &p.X; p.Y++; println(*r)",
        "r := &p.X; println(*r); p = Pair{}",
        "r := &mut p; touch(&mut r.X, &mut r.Y)",
        "r := &mut p.Y; s := &mut p.X; touch(r,s)",
    ] {
        check(&program(body)).unwrap();
    }
    for body in [
        "touch(&mut p.X, &mut p.X)",
        "r := &p.X; p.X++; println(*r)",
        "r := &p.X; p = Pair{}; println(*r)",
        "r := &mut p; touch(&mut r.X, &mut r.X)",
        "r := &mut p.X; touch(r,&mut p.X)",
        "r := &p.Y; p.Inc(); println(*r)",
        "r := &mut p.X; println(p.Read()); *r++",
    ] {
        reject(body, "E201");
    }
}
#[test]
fn nominal_types_and_permissions() {
    for body in [
        "p = Other{}",
        "p.X = true",
        "a = [3]int{}",
        "if 1 {}",
        "flag++",
        "println(p)",
        "i = flag",
        "a[flag] = 3",
    ] {
        reject(body, "E102");
    }
    reject("p = Pair{X: 1, X: 2}", "E101");
    reject("p.Missing++", "E101");
    reject("r := &p; r.Inc()", "E203");
    reject("r := &p; r.X++", "E202");
    reject("r := &a; r[1] = 3", "E202");
    reject("r := &p; touch(&mut r.X, &mut r.Y)", "E203");
}
#[test]
fn checked_array_access() {
    check(&program("touch(&mut a[0], &mut a[1])")).unwrap();
    reject("touch(&mut a[i], &mut a[1])", "E201");
    reject("a[2]++", "E104");
    reject("a = [2]int{1,2,3}", "E104");
    reject("var b [0]int; println(b[0])", "E104");
    let ir = emit_llvm(&program("r := &mut a[i]; *r++")).unwrap();
    let ir = ir.split_once("define i32 @main()").unwrap().1;
    assert!(ir.find("icmp ult i64").unwrap() < ir.find("getelementptr [2 x i64]").unwrap());
    assert!(ir.contains("call void @llvm.trap()"));
}
#[test]
fn live_on_reachable_paths() {
    for body in [
        "r := &i; if flag { println(*r) } else { i++ }",
        "r := &i; if flag { i++; return }; println(*r)",
        "for flag { r := &i; println(*r); i++ }",
        "r := &i; for flag { println(*r); i++; break }",
    ] {
        check(&program(body)).unwrap();
    }
    for body in [
        "r := &i; if flag { i++ }; println(*r)",
        "r := &i; for flag { println(*r); i++ }",
        "r := &i; for flag { println(*r); i++; continue }",
        "r := &i; for flag { i++; break }; println(*r)",
    ] {
        reject(body, "E201");
    }
}
#[test]
fn scopes_and_terminators() {
    reject("if flag { n := 1 }; println(n)", "E101");
    reject("for j := 0; j < 1; j++ {}; j++", "E101");
    reject("if flag { return } else { return }; i++", "E103");
    reject("break", "E103");
    reject("continue", "E103");
    reject("for ; flag; j := 2 {}", "E102");
    check(&program("if flag { j := 1 } else { j := 2 }; j := 3")).unwrap();
}
