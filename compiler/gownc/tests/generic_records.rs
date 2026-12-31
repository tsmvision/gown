use gownc::{check_with_packages, emit_llvm_with_packages, Options, Package};
const QUEUE: Package<'static> = Package {
    path: "demo/queue",
    source: include_str!("../../../examples/local/demo/queue.gown"),
};
const RELAY: Package<'static> = Package {
    path: "demo/relay",
    source: include_str!("../../../examples/local/demo/relay.gown"),
};

fn reject(s: &str, code: &str) -> gownc::Diagnostic {
    let opts = Options::default();
    let err = check_with_packages(s, opts, &[QUEUE]).expect_err(s);
    assert_eq!(emit_llvm_with_packages(s, opts, &[QUEUE]).unwrap_err(), err);
    assert_eq!(err.diagnostic.code, code, "{s}: {:?}", err.diagnostic);
    err.diagnostic
}

#[test]
fn two_paths_to_the_same_package_share_one_layout_per_type_argument() {
    let source = include_str!("../../../examples/queue.gown");
    let opts = Options::default();
    let ir = emit_llvm_with_packages(source, opts, &[QUEUE, RELAY]).unwrap();
    // The relay symbol includes its command-line package slot. Queue specializations must stay the same.
    let reordered = emit_llvm_with_packages(source, opts, &[RELAY, QUEUE]).unwrap();
    assert_eq!(ir.replace("@gown.local.1.", "@gown.local.0."), reordered);
    assert_eq!(
        ir.lines()
            .filter(
                |l| l.starts_with("define internal void @gown.method.") && l.contains(".Enqueue(")
            )
            .count(),
        2
    );
    assert!(ir.contains(".Enqueue(ptr %a0, i64 %a1)"));
    assert!(ir.contains(".Enqueue(ptr %a0, %buf %a1)"));
    let original = include_str!("../../../tests/pass/go-queue.gown");
    let aliased = original
        .replace("import ", "import fifo ")
        .replace("queue.Queue", "fifo.Queue");
    assert_eq!(
        emit_llvm_with_packages(original, opts, &[QUEUE]).unwrap(),
        emit_llvm_with_packages(&aliased, opts, &[QUEUE]).unwrap()
    );
}

#[test]
fn selected_layout_preserves_receiver_and_element_permissions() {
    let d = reject(include_str!("../../../tests/fail/queue-loan.gown"), "E201");
    assert_eq!(
        (d.span.line, d.related[0].0.line, d.related[1].0.line),
        (10, 9, 11)
    );
    reject(
        include_str!("../../../tests/fail/queue-receiver.gown"),
        "E203",
    );
    reject(include_str!("../../../tests/fail/queue-moved.gown"), "E204");
    reject(include_str!("../../../tests/fail/queue-args.gown"), "E102");
    reject(
        include_str!("../../../tests/fail/exchange-loan.gown"),
        "E201",
    );
    reject(
        "package main\nimport \"slices\"\nfunc main(){a:=[]int{1}; slices.Exchange(&mut a,1,2)}",
        "E104",
    );
}

#[test]
fn check_every_declared_argument_even_without_a_call() {
    let d = reject(
        include_str!("../../../tests/fail/record-compare.gown"),
        "E102",
    );
    assert!(d
        .related
        .iter()
        .any(|(_, msg)| msg.contains("Pair[[]byte]")));
    reject(include_str!("../../../tests/fail/record-args.gown"), "E102");
    for decl in [
        "type T[A int|int64] struct{ Value A }",
        "type T[A copyable|int] struct{Value A}",
        "type T[A any] struct{Value A}\nfunc (t &T[A]) Bad(){t.Value=t.Value}",
    ] {
        let s = format!("package main\n{decl}\nfunc main(){{}}");
        reject(&s, if decl.contains("Bad") { "E202" } else { "E102" });
    }
    let source = include_str!("../../../examples/generic-records.gown");
    let ir = gownc::emit_llvm(source).unwrap();
    assert!(ir.contains("call %buf @owners.clone.bytes("));
    assert!(ir.contains("call void @nested.drop."));
}
