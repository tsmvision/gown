use gownc::{check, check_with, emit_llvm, Options, Profile};

fn reject(source: &str, code: &str) -> String {
    let d = check(source).expect_err(source);
    assert_eq!(d.code, code, "{source}: {d}");
    assert_eq!(emit_llvm(source).unwrap_err(), d);
    d.to_string()
}

#[test]
fn reserved_owners_stay_available_for_borrows_only() {
    let source = include_str!("../../../examples/first-line.gown");
    for (stmt, code) in [
        ("defer f.Close(); f.Close()", "E206"),
        ("defer f.Close(); defer f.Close()", "E206"),
        ("defer f.Close(); other := f", "E206"),
        ("defer f.Close(); var other os.File; f = other", "E206"),
        ("defer f.Read()", "E206"),
        ("if true { defer f.Close() }", "E206"),
        ("for false { defer f.Close() }", "E206"),
        ("f.Close(); f.Close()", "E204"),
        ("f.Close(); defer f.Close()", "E204"),
        ("if true { f.Close() }", "E204"),
    ] {
        reject(&source.replace("defer f.Close()", stmt), code);
    }
    let fake = "package main\ntype Thing struct {}\nfunc (t Thing) Close() {}\nfunc main() { var t Thing; defer t.Close() }";
    reject(fake, "E206");
    let d = reject(
        include_str!("../../../tests/fail/deferred-move.gown"),
        "E206",
    );
    assert!(d.contains("deferred close"));
    let opts = Options {
        profile: Profile::Alloc,
        ..Options::default()
    };
    assert_eq!(check_with(source, opts).unwrap_err().code, "E302");
}

#[test]
fn scanner_lends_one_line_until_its_last_use() {
    let source = include_str!("../../../examples/first-line.gown").replace("defer f.Close()", "");
    for (before, code) in [
        ("f.Close()", "E201"),
        ("moved := f", "E201"),
        ("p := &mut f", "E201"),
        ("another := bufio.NewScanner(&mut f)", "E201"),
        ("moved := s", "E205"),
        ("var p []byte; f.Read(&mut p)", "E201"),
    ] {
        reject(
            &source.replace("if s.Scan()", &format!("{before}; if s.Scan()")),
            code,
        );
    }
    check(&source.replace("if s.Scan()", "defer f.Close(); if s.Scan()")).unwrap();
    check(&source.replace(
        "return s.Text(), nil",
        "text := s.Text(); f.Close(); return text, nil",
    ))
    .unwrap();
    let d = reject(include_str!("../../../tests/fail/next-scan.gown"), "E201");
    assert!(d.contains("Scan") && d.contains("token"));
    reject(
        r#"package main
import ("bufio"; "io")
func bad(r &mut io.Reader) &[]byte {
    s := bufio.NewScanner(r)
    return s.Bytes()
}
func main() {}"#,
        "E205",
    );
}

#[test]
fn reader_adaptation_checks_both_borrows_and_results() {
    let source = include_str!("../../../tests/pass/scanner.gown");
    check(source).unwrap();
    for (old, new, code) in [
        ("s &mut Small", "s &Small", "E202"),
        ("p &mut []byte", "p &[]byte", "E202"),
        ("NewScanner(&mut src)", "NewScanner(src)", "E203"),
        ("NewScanner(&mut src)", "NewScanner(&src)", "E102"),
        ("Read(p", "Other(p", "E102"),
        ("if other.Scan()", "src.Pos++; if other.Scan()", "E201"),
    ] {
        reject(&source.replace(old, new), code);
    }
    let source = r#"package main
import "io"
type Data struct {}
func (d &mut Data) Read(p &mut []byte) (int, error) { return 0, io.EOF }
func use(r &mut io.Reader, d &mut Data) {}
func main() { var d Data; use(&mut d, &mut d) }"#;
    reject(source, "E201");
    reject(&source.replace("r &mut io.Reader", "r io.Reader"), "E102");
    reject(
        &source.replace("(int, error) { return 0, io.EOF }", "int { return 0 }"),
        "E102",
    );
}
