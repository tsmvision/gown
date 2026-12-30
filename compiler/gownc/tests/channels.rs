use gownc::{check, check_with, emit_llvm, emit_llvm_with, Diagnostic, Options, Profile};

fn reject(src: &str, expected: &str) -> Diagnostic {
    let diag = check(src).expect_err(src);
    assert_eq!(diag.code, expected, "{src}: {diag}");
    assert_eq!(emit_llvm(src).unwrap_err(), diag);
    diag
}

fn program(body: &str) -> String {
    format!("package main\nfunc main() {{ {body} }}")
}

#[test]
fn directions_are_enforced_at_the_operation_and_at_calls() {
    let diag = reject(
        include_str!("../../../tests/fail/channel-direction.gown"),
        "E102",
    );
    assert_eq!((diag.span.line, diag.span.column), (4, 5));
    assert_eq!(diag.related[0].0.line, 3);
    assert!(diag.message.contains("receive-only"));
    for body in [
        "ch := make(chan<- int, 1); <-ch",
        "ch := make(<-chan int); close(ch)",
        "ch := make(chan<- int); for v := range ch { println(v) }",
        "ch := make(chan bool, 2); ch <- 1",
        "var in <-chan int; var out chan<- int = in",
        "var in <-chan int; var both chan int = in",
        "ch := make(chan int, 2); for i, v := range ch {}",
        "n := 3; n <- 42",
        "ch := make(chan int, 1); close(ch, ch)",
        "ch := make(chan int, 1); ch <- &ch",
    ] {
        let code = if body.ends_with("&ch") {
            "E205"
        } else {
            "E102"
        };
        reject(&program(body), code);
    }
    reject(
        "package main\nfunc take(c chan int) {}\nfunc main(){var c <-chan int; take(c)}",
        "E102",
    );
}

#[test]
fn closing_one_handle_closes_all_known_aliases() {
    let diag = reject(
        include_str!("../../../tests/fail/channel-closed.gown"),
        "E208",
    );
    assert_eq!((diag.span.line, diag.span.column), (7, 5));
    assert_eq!(diag.related[0].0.line, 6);
    for body in [
        "var c chan bool; close(c)",
        "c := make(chan int); close(c); close(c)",
        "c := make(chan int); c = nil; close(c)",
        "c := make(chan int); if true {close(c)} else {close(c)}; c <- 5",
    ] {
        reject(&program(body), "E208");
    }
    // A replacement or a close on just one incoming branch is different.
    check(&program(
        "c := make(chan int); close(c); c = make(chan int); close(c)",
    ))
    .unwrap();
    check("package main\nfunc put(c chan int, stop bool) { if stop {close(c)}; c <- 42 }\nfunc main() {}").unwrap();
}

#[test]
fn channel_capacity_and_profile_are_checked_before_emission() {
    for body in [
        "c := make(chan int, -1)",
        "n := -3; c := make(chan int, n)",
        "c := make(chan int, 1152921504606846970)",
    ] {
        reject(&program(body), "E105");
    }
    let src = program("c := make(chan uint32, 2); c <- 4294967295; close(c)");
    for profile in [Profile::Core, Profile::Alloc] {
        let options = Options {
            profile,
            ..Options::default()
        };
        let d = check_with(&src, options).unwrap_err();
        assert_eq!(d.code, "E302");
        assert_eq!(emit_llvm_with(&src, options).unwrap_err(), d);
    }
    let ir = emit_llvm_with(
        &src,
        Options {
            external_allocator: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(ir.contains("@gown_alloc_zeroed("));
    assert!(!ir.contains("@calloc("));
    assert!(!emit_llvm(&program("println(42)"))
        .unwrap()
        .contains("@chan."));
}

#[test]
fn arrow_is_distinct_from_comparison_and_negation() {
    check(&program("x := -2; if x < -1 { println(x) }")).unwrap();
    reject(&program("x := -2; x<-1"), "E102");
    reject(&program("ch := make(chan int); ch <-"), "E002");
    reject(&program("ch := make(chan int); x := <-"), "E002");
    check(include_str!("../../../tests/pass/channel-queue.gown")).unwrap();
    check(include_str!("../../../examples/channels.gown")).unwrap();
}
