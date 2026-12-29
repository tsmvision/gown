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
    let method = "func (h &Handle) Close() int { return 0 }";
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

#[test]
fn explicit_fallible_cleanup_consumes_even_on_error() {
    let moved = include_str!("../../../tests/fail/close-moved.gown");
    let d = reject(moved, "E204");
    assert_eq!((d.span.line, d.related[0].0.line), (11, 10));
    let loan = include_str!("../../../tests/fail/close-loan.gown");
    let d = reject(loan, "E201");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (11, 10, 12)
    );
    for use_after in [
        "job.Close()",
        "if err != nil { println(job.ID) }",
        "if err == nil { next := job }",
    ] {
        reject(&moved.replace("println(job.ID)", use_after), "E204");
    }
    let ok = moved.replace("println(job.ID)", "job = Job{}; println(job.Close())");
    check(&ok).unwrap();
    for (from, to, code) in [
        ("err := job.Close()", "r := &job; err := r.Close()", "E206"),
        (
            "err := job.Close()",
            "r := &mut job; err := r.Close()",
            "E206",
        ),
        ("err := job.Close()", "err := job.Close(1)", "E102"),
        ("Close() error", "Close() (error, error)", "E206"),
        ("Close() error", "Close() bool", "E206"),
        ("(j &Job)", "(j &mut Job)", "E206"),
        ("(j &Job)", "(j Job)", "E206"),
        ("return nil", "return j.Close()", "E206"),
    ] {
        reject(&ok.replace(from, to), code);
    }
    let sample = include_str!("../../../examples/fallible-cleanup.gown");
    let ir = emit_llvm(sample).unwrap();
    assert!(ir.contains("call %error @gown.method.0.Close(ptr %receiver)"));
    assert!(!ir.contains("call void @gown.method.0.Close("));
}

#[test]
fn integer_only_fallible_cleanup_in_core_keeps_errors_as_values() {
    let source = r#"package device
@drop(Stop) type Channel struct { Number uint32 }
func (c &Channel) Stop() error { return nil }
func close(c Channel) error { return c.Stop() }
func leave() { var ch Channel }"#;
    for target in [Target::Host, Target::CortexM4] {
        let ir = emit_llvm_with(
            source,
            Options {
                library: true,
                profile: Profile::Core,
                target,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(ir.matches("call %error @gown.method.0.Stop(").count(), 2);
        assert!(!ir.contains("@calloc") && !ir.contains("@free") && !ir.contains("@printf"));
    }
}

#[test]
fn a_deferred_cleanup_protects_the_whole_record_but_keeps_fields_usable() {
    let src = include_str!("../../../tests/fail/close-reserved.gown");
    let d = reject(src, "E206");
    assert_eq!((d.span.line, d.related[0].0.line), (12, 11));
    assert!(d.message.contains("replace"));
    for change in [
        "job = Job{}",
        "job.Finish()",
        "defer job.Finish()",
        "copy := job",
        "if true { copy := job }",
        "ref := &mut job; replace(ref)",
        "defer job.Finish(0)",
    ] {
        reject(&src.replace("replace(&mut job)", change), "E206");
    }
    let previous = src
        .replace("defer job.Finish()", "ref := &mut job; defer job.Finish()")
        .replace("replace(&mut job)", "replace(ref)");
    let d = reject(&previous, "E206");
    assert_eq!(d.related.len(), 2);
    assert!(d.message.contains("exclusive borrow"));
    let before = src
        .replace("defer job.Finish()", "job.Finish(); defer job.Finish()")
        .replace("replace(&mut job)", "");
    reject(&before, "E204");
    for body in [
        "p := &mut job.ID; defer job.Finish(); *p++",
        "p := &job; defer job.Finish(); println(p.ID)",
        "p := &mut job; replace(p); defer job.Finish()",
        "defer job.Finish(); job.ID = 7; job.ID++; println(job.ID)",
    ] {
        check(&src.replace("defer job.Finish()\n\treplace(&mut job)", body)).unwrap();
    }
    let valid = include_str!("../../../examples/deferred-cleanup.gown");
    check(valid).unwrap();
    reject(
        &valid.replace("defer first.Finish()", "s := &first; defer s.Finish()"),
        "E206",
    );
    reject(
        &valid.replace("defer first.Finish()", "if early { defer first.Finish() }"),
        "E206",
    );
}
