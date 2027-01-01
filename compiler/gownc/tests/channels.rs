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

#[test]
fn owner_transfers_end_the_senders_access() {
    let d = reject("package main\nfunc work(b []byte) {}\nfunc main(){ b := []byte{1}; v := b[:]; go work(v) }", "E205");
    assert!(d.message.contains("borrowed value 'v'"));
    assert_eq!(d.related[0].0.line, 3);
    let moved = reject(
        include_str!("../../../tests/fail/channel-moved.gown"),
        "E204",
    );
    assert_eq!((moved.span.line, moved.related[0].0.line), (7, 6));
    assert!(moved.message.contains("data"));
    let loan = reject(
        include_str!("../../../tests/fail/channel-loan.gown"),
        "E201",
    );
    assert_eq!(
        (
            loan.span.line,
            loan.related[0].0.line,
            loan.related[1].0.line
        ),
        (7, 6, 8)
    );
    assert!(loan.message.contains("move"));
    reject("package main\nfunc use(b []byte) {}\nfunc main(){ b := []byte{1}; go use(b); println(len(b)) }", "E204");
    reject("package main\nfunc use(b []byte) {}\nfunc main(){ b := []byte{1}; v := b[:]; go use(b); println(v[0]) }", "E201");
    reject(
        &program("s := \"a\"; q := make(chan string, 1); q <- s; println(s)"),
        "E204",
    );
    reject(
        &program("data := []byte{1}; view := data[:]; q := make(chan []byte, 1); q <- view"),
        "E205",
    );
    check(&program("data := []byte{1}; view := data[:]; println(view[0]); q := make(chan []byte, 1); q <- data; data = <-q; println(data[0])")).unwrap();
}

#[test]
fn nontransferable_fields_and_cycles_are_rejected() {
    for body in [
        "q := make(chan chan int)",
        "q := make(chan &int)",
        "q := make(chan map[string]int)",
        "q := make(chan error)",
    ] {
        reject(&program(body), "E102");
    }
    reject("package main\nimport \"os\"\ntype Job struct { file os.File }\nfunc main(){ q := make(chan Job) }", "E102");
    let field = reject(
        "package main\ntype Job struct { ref &int }\nfunc main(){ q := make(chan Job) }",
        "E205",
    );
    assert_eq!(field.span.line, 2);
    assert!(field.message.contains("borrowed field"));
    reject(
        &program("q := make(chan []byte, 400000000000000000)"),
        "E105",
    );
}

#[test]
fn queues_transfer_descriptors_and_drop_abandoned_owners() {
    for source in [
        include_str!("../../../examples/channel-transfer.gown"),
        include_str!("../../../tests/pass/channel-payloads.gown"),
    ] {
        check(source).unwrap();
        let ir = emit_llvm(source).unwrap();
        assert!(ir.contains("define internal void @chan.drop."));
        assert!(ir.contains("call void %drop(ptr %slot)"));
    }
}

#[test]
fn rendezvous_and_queued_messages_have_the_same_transfer_rules() {
    let sync = include_str!("../../../examples/channel-transfer.gown");
    let buffered = include_str!("../../../tests/pass/channel-buffered.gown");
    for (capacity, source) in [(0, sync), (1, buffered)] {
        let ir = emit_llvm(source).unwrap();
        let make = format!("call ptr @chan.make(i64 {capacity}, i64 3,");
        assert_eq!(ir.matches(&make).count(), 2);
        let source = source.replace("jobs <- data", "jobs <- data; println(data[0])");
        let d = reject(&source, "E204");
        assert_eq!(d.span.line, d.related[0].0.line);
        assert!(d.related[0].0.column < d.span.column);
    }
    let borrowed = include_str!("../../../tests/fail/channel-borrowed.gown");
    for payload in ["data", "*data"] {
        let d = reject(&borrowed.replace("*data", payload), "E205");
        assert_eq!((d.span.line, d.related[0].0.line), (4, 3));
        assert!(d.message.contains("borrowed value 'data'"));
    }
    let wrong = borrowed.replace("chan<- []byte", "<-chan []byte");
    let d = reject(&wrong, "E102");
    assert_eq!((d.span.line, d.related[0].0.line), (4, 3));
    assert!(d.message.contains("receive-only"));
    check("package main\nfunc send(out chan<- int, n &int) { out <- *n }\nfunc main() {}").unwrap();
}
