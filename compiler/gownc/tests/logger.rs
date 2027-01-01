use gownc::{check, emit_llvm};

#[test]
fn loggers_keep_one_exclusive_writer_and_cannot_escape() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/logger-arg.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/logger-clone.gown"),
            11,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/logger-defer.gown"),
            10,
            "E206",
        ),
        (
            include_str!("../../../tests/fail/logger-double.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/logger-flags.gown"),
            10,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/logger-move.gown"),
            10,
            "E205",
        ),
        (
            include_str!("../../../tests/fail/logger-overlap.gown"),
            10,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/logger-prefix.gown"),
            10,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/logger-readonly.gown"),
            11,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/logger-spread.gown"),
            12,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/logger-task.gown"),
            10,
            "E205",
        ),
    ] {
        let error = check(src).unwrap_err();
        assert_eq!((error.span.line, error.code), (line, code), "{src}");
        assert_eq!(emit_llvm(src).unwrap_err(), error);
    }
}

#[test]
fn logger_requires_std_and_is_reserved_in_the_module_catalog() {
    use gownc::{check_with, Options, Profile};
    assert!(gownc::standard_packages().any(|path| path == "log"));
    assert!(!gownc::is_local_package_path("log"));
    for profile in [Profile::Core, Profile::Alloc] {
        let source = "package main\nimport \"log\"\nfunc main() {}";
        let error = check_with(
            source,
            Options {
                profile,
                ..Options::default()
            },
        )
        .unwrap_err();
        assert_eq!((error.code, error.span.line), ("E302", 2));
    }
}

#[test]
fn unused_logger_releases_prefix_immediately_and_leaves_writer_available() {
    let src = r#"package main
import "log"
type Sink struct { N int }
func (w &mut Sink) Write(p &[]byte) (int, error) { return len(p), nil }
func main() {
    var w Sink
    log.New(&mut w, "unused", 0)
    w.N = 11
}
"#;
    let ir = emit_llvm(src).unwrap();
    let main = ir.split("= call %logger @gown.log.New(").nth(1).unwrap();
    assert!(main.contains("extractvalue %logger"));
    assert_eq!(main.matches("call void @buf.drop(%buf %prefix").count(), 1);
    let err = check(
        &src.replace("log.New(", "println(log.New(")
            .replace(", 0)", ", 0))"),
    )
    .unwrap_err();
    assert_eq!(err.code, "E205");
    assert!(err.message.contains("logger"));
}
