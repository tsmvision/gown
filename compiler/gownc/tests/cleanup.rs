use gownc::{check, emit_llvm, emit_llvm_with, Diagnostic, Options, Profile, Span, Target};

fn reject(source: &str, code: &str) -> Diagnostic {
    let d = check(source).expect_err(source);
    assert_eq!(d.code, code, "{source}: {d}");
    assert_eq!(emit_llvm(source).unwrap_err(), d);
    d
}

#[test]
fn cleanup_is_a_single_checked_method_on_the_named_owner() {
    let source = include_str!("../../../tests/fail/drop-signature.gown");
    let method = "func (h &Handle) Close() error { return nil }";
    for declaration in [
        method,
        "",
        "func Close() {}",
        "func (h Handle) Close() {}",
        "func (h &mut Handle) Close() {}",
        "func (h &Handle) Close(n int) {}",
        "type Other struct {}\nfunc (h &Other) Close() {}",
    ] {
        let d = reject(&source.replace(method, declaration), "E206");
        assert_eq!(d.span, Span { line: 3, column: 7 });
        assert!(d.help.unwrap().contains("func (r &Handle) Close()"));
    }
    let good = source.replace(method, "func (h &Handle) Close() {}");
    check(&good).unwrap();
    check(&good.replace("@drop(Close)\n", "@drop(Close) ")).unwrap();
    for annotation in [
        "@drop()",
        "@drop(Close) @repr(C)",
        "@drop(Close) @drop(Close)",
    ] {
        reject(&good.replace("@drop(Close)", annotation), "E002");
    }
    let d = reject(
        &good.replace("var h Handle", "var h Handle; defer h.Close()"),
        "E206",
    );
    assert!(d.message.contains("automatically"));
    assert_eq!(d.related[0].0.line, 3);
}

#[test]
fn automatic_cleanup_cannot_be_called_or_take_ownership_from_the_receiver() {
    let sample = include_str!("../../../tests/fail/drop-direct.gown");
    let d = reject(sample, "E206");
    assert_eq!(d.span.line, 10);
    assert_eq!(d.related[0].0.line, 3);
    assert!(d.message.contains("Release"));
    assert!(d.help.unwrap().contains("scope"));
    let good = sample.replace("t.Release()", "");
    for (body, code) in [
        ("t.Release()", "E206"),
        ("t.ID = 2", "E202"),
        ("moved := *t", "E205"),
    ] {
        reject(
            &good.replace("Release() {}", &format!("Release() {{ {body} }}")),
            code,
        );
    }
    check(&good).unwrap();
}

#[test]
fn transfers_and_replacement_obey_move_and_loan_checks() {
    let src = include_str!("../../../tests/fail/drop-moved.gown");
    let d = reject(src, "E204");
    assert_eq!(d.span.line, 11);
    assert_eq!(d.related[0].0.line, 10);
    for (statement, code) in [
        ("if t.ID == 7 { other := t }; println(t.ID)", "E204"),
        ("r := &t.ID; t = Ticket{}; println(*r)", "E201"),
        ("r := &t.ID; other := t; println(*r)", "E201"),
        ("other := t; t.ID = 2", "E204"),
    ] {
        reject(&src.replace("other := t\n\tprintln(t.ID)", statement), code);
    }
    check(include_str!("../../../tests/pass/drop-paths.gown")).unwrap();
    check(include_str!("../../../tests/pass/drop-fields.gown")).unwrap();
}

#[test]
fn json_and_c_cannot_construct_or_reinterpret_an_owner() {
    let src = r#"package main
import "encoding/json"
@drop(Finish) type Job struct { ID int }
func (j &Job) Finish() {}
func main() { var data []byte; var job Job; json.Unmarshal(data, &mut job) }"#;
    assert!(reject(src, "E102").message.contains("cleanup"));
    let foreign = r#"package main
@drop(Finish) type Job struct { ID int }
func (j &Job) Finish() {}
extern "C" { func use(j &Job) }
func main() {}"#;
    reject(foreign, "E301");
}

#[test]
fn core_records_need_no_allocator_even_for_discarded_results() {
    let src = "package device
@drop(Release) type Ticket struct { ID int }
func (t &Ticket) Release() {}
func issue() Ticket { return Ticket{ID: 1} }
func work() { var initial Ticket; issue() }";
    for target in [Target::Host, Target::CortexM4] {
        let ir = emit_llvm_with(
            src,
            Options {
                library: true,
                profile: Profile::Core,
                target,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(ir.contains("call void @gown.method.0.Release("));
        for forbidden in ["@calloc", "@free", "@gown_alloc", "%buf", "@printf"] {
            assert!(!ir.contains(forbidden), "{forbidden} in {ir}");
        }
    }
}
