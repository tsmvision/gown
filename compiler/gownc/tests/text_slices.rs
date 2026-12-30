use gownc::{check, emit_llvm, Diagnostic};

fn program(body: &str) -> String {
    format!(
        r#"package main
import "strings"
func cut(s &string, lo, hi int) &string {{ return s[lo:hi] }}
func window(s &string, start, size int) &string {{ return s[start:start+size] }}
func inside(s &string) &string {{ return s[1:len(s)-1] }}
func main() {{
    s := "xλ猫y"
    {body}
}}"#
    )
}

fn reject(src: &str, code: &str) -> Diagnostic {
    let d = check(src).expect_err(src);
    assert_eq!(d.code, code, "{src}: {d}");
    assert_eq!(d, emit_llvm(src).unwrap_err());
    d
}

#[test]
fn check_every_boundary_pair_before_emitting_ir() {
    let input = "xλ猫y";
    for lo in 0..=input.len() {
        for hi in 0..=input.len() {
            let direct = format!("v := s[{lo}:{hi}]");
            let call = format!("v := cut(s,{lo},{hi})");
            for body in [direct, call] {
                let src = program(&body);
                if lo <= hi && input.is_char_boundary(lo) && input.is_char_boundary(hi) {
                    emit_llvm(&src).unwrap();
                    reject(
                        &program(&format!("{body}; println(v[{}])", hi - lo)),
                        "E104",
                    );
                } else {
                    let d = reject(&src, "E104");
                    assert_eq!(d.span.line, 8);
                    if !input.is_char_boundary(lo) || !input.is_char_boundary(hi) {
                        assert!(d.message.contains("UTF-8"), "{body}: {d}");
                        assert_eq!(d.related[0].0.line, 7);
                    }
                }
            }
        }
    }
}

#[test]
fn retain_text_and_origin_across_moves_clones_and_nested_slices() {
    for body in [
        "v := s[1:6]; println(v[2:5])",
        "v := inside(s); println(v[:2]); s = \"other\"",
        "c := strings.Clone(s[1:]); s = \"\"; println(c[:2])",
        "d := make([]byte, 5); println(copy(&mut d, s[1:6]))",
        "v := window(s,1,5); println(v[4])",
        "s = \"abcdefg\"; println(s[2:3])",
        "var z string; println(z[:0]); println(z[0:])",
        "i := len(s)-1; println(s[i:])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    for body in [
        "m := s; println(m[2:])",
        "v := s[1:]; println(v[1:])",
        "v := inside(s); println(v[1:])",
        "v := cut(s,1,6); println(v[:3])",
        "v := window(s,1,3)",
        "c := strings.Clone(s[1:]); s = \"\"; println(c[1:])",
        "c := strings.Clone(\"λ\"); println(c[1:])",
        "println(inside(\"λy\"))",
        "i := 2; println(s[i:])",
        "s = \"aλ\"; println(s[2:])",
    ] {
        assert!(
            reject(&program(body), "E104").message.contains("UTF-8"),
            "{body}"
        );
    }
    // Equal byte lengths alone do not establish identical UTF-8 boundaries.
    let maybe = r#"package main
func read(flag bool) {
    s := "λ"
    if flag { s = "ab" }
    println(s[:1])
}
func main() { read(true) }"#;
    emit_llvm(maybe).unwrap();
    reject(&maybe.replace("s[:1]", "s[:3]"), "E104");
}

#[test]
fn text_views_are_immutable_and_tied_to_the_original_owner() {
    for (body, code) in [
        ("v := s[:]; s = \"\"; println(v)", "E201"),
        ("v := inside(s); m := s; println(v)", "E201"),
        ("v := &mut s[1:3]", "E202"),
        ("v := s[1:3]; v[0] = 0", "E202"),
        ("v := s[1:3]; m := v", "E205"),
        ("v := s[1:3]; println(cap(v))", "E102"),
        ("for range s[:] {}", "E102"),
        ("println(s[0:8])", "E104"),
        ("println(s[-1:])", "E104"),
        ("println(s[6:1])", "E104"),
    ] {
        reject(&program(body), code);
    }
    for (src, line, col, code) in [
        (
            include_str!("../../../tests/fail/text-split.gown"),
            6,
            16,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/text-slice-return.gown"),
            6,
            16,
            "E104",
        ),
        (
            include_str!("../../../tests/fail/text-slice-mutation.gown"),
            5,
            10,
            "E202",
        ),
    ] {
        let d = reject(src, code);
        assert_eq!((d.span.line, d.span.column), (line, col));
    }
    reject(
        "package main\nfunc leak(s string) &string { return s[1:] }\nfunc main() {}",
        "E205",
    );
    reject(
        "package main\nextern \"C\" { func putchar(x int) int }\nfunc main() {}",
        "E301",
    );
}

#[test]
fn unknown_endpoints_check_both_boundaries_after_range_validation() {
    let ir = emit_llvm(include_str!("../../../examples/text-slices.gown")).unwrap();
    let helper = ir
        .split_once("define internal %buf @string.slice(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    assert_eq!(helper.matches("call void @string.boundary").count(), 2);
    assert!(
        helper.find("call %buf @buf.slice").unwrap()
            < helper.find("call void @string.boundary").unwrap()
    );
    assert!(!helper.contains("@string.own"));
}
