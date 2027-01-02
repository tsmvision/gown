use gownc::{check, check_with, emit_llvm, Options, Profile};

#[test]
fn all_time_encoders_resolve_across_imports_and_interface_calls() {
    let src = include_str!("../../../tests/pass/go-timewire.gown");
    let alias = src
        .replace("\"time\"", "clock \"time\"")
        .replace("time.", "clock.");
    for program in [src, &alias] {
        let ir = emit_llvm(program).unwrap();
        for name in [
            "time.Time.MarshalText",
            "time.Time.GobDecode",
            "time.Time.UnmarshalBinary",
            "time.Time.AppendBinary",
            "time.Time.MarshalJSON",
            "time.Time.UnmarshalJSON",
            "time.readRFC3339",
        ] {
            let symbol = format!("@gown.{name}(");
            assert_eq!(
                ir.lines()
                    .filter(|line| line.starts_with("define ") && line.contains(&symbol))
                    .count(),
                1,
                "{name}"
            );
        }
    }
}

#[test]
fn method_sets_require_exact_receiver_and_parameter_types() {
    let src = r#"package main
import "time"
type Decoder interface {
    mut UnmarshalBinary(data &[]byte) error
}
func read(d &mut Decoder) {
    b := []byte{1}
    d.UnmarshalBinary(b)
}
func main() {
    var t time.Time
    read(&mut t)
}"#;
    check(src).unwrap();
    assert_eq!(
        check_with(
            src,
            Options {
                profile: Profile::Alloc,
                ..Options::default()
            }
        )
        .unwrap_err()
        .code,
        "E302"
    );
    for bad in [
        src.replace("mut UnmarshalBinary", "UnmarshalBinary"),
        src.replace("time.Time", "time.Location"),
        src.replace("data &[]byte", "data []byte"),
    ] {
        let err = check(&bad).unwrap_err();
        assert_eq!(err.code, "E102", "{bad}");
        assert_eq!(err, emit_llvm(&bad).unwrap_err());
    }
}

#[test]
fn wrong_timewire_calls_and_borrows_fail_before_emission() {
    for (src, line, code) in [
        (
            include_str!("../../../tests/fail/timewire-marshal.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-result.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-type.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-append.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-binary.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-arity.gown"),
            8,
            "E102",
        ),
        (
            include_str!("../../../tests/fail/timewire-private.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timewire-internal.gown"),
            8,
            "E101",
        ),
        (
            include_str!("../../../tests/fail/timewire-moved.gown"),
            9,
            "E204",
        ),
        (
            include_str!("../../../tests/fail/timewire-prefix.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timewire-borrow.gown"),
            9,
            "E201",
        ),
        (
            include_str!("../../../tests/fail/timewire-shared.gown"),
            9,
            "E203",
        ),
        (
            include_str!("../../../tests/fail/timewire-worker.gown"),
            9,
            "E207",
        ),
    ] {
        let err = check(src).unwrap_err();
        assert_eq!((err.span.line, err.code), (line, code), "{src}");
        assert_eq!(err, emit_llvm(src).unwrap_err());
    }
}
