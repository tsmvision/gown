use gownc::{check, emit_llvm};

fn reject(src: &str, code: &str, line: usize) {
    let d = check(src).expect_err(src);
    assert_eq!((d.code, d.span.line), (code, line), "{src}: {d}");
    assert_eq!(emit_llvm(src).unwrap_err(), d);
}

#[test]
fn shared_methods_and_exclusive_updates_across_imported_interfaces() {
    let app = include_str!("../../../tests/pass/go-heap.gown");
    let ir = emit_llvm(app).unwrap();
    for operation in [
        "sort.Sort",
        "sort.Stable",
        "sort.IsSorted",
        "sort.Strings",
        "sort.SearchStrings",
        "heap.Init",
        "heap.Remove",
        "heap.Fix",
        "heap.Push",
        "heap.Pop",
    ] {
        assert!(ir.contains(&format!("@gown.{operation}(")));
    }
    let alias = app
        .replace("\"container/heap\"", "pq \"container/heap\"")
        .replace("heap.", "pq.");
    check(&alias).unwrap();
    let overlap = include_str!("../../../tests/fail/heap-overlap.gown");
    reject(overlap, "E201", 15);
    check(&overlap.replace(
        "heap.Remove(&mut h, h.n-1)",
        "i:=h.n-1; heap.Remove(&mut h, i)",
    ))
    .unwrap();
    let shared = include_str!("../../../tests/fail/heap-shared.gown");
    reject(shared, "E203", 6);
    check(&shared.replace("&heap.Interface", "&mut heap.Interface")).unwrap();
    reject(
        include_str!("../../../tests/fail/sort-text-loan.gown"),
        "E201",
        7,
    );
}

#[test]
fn negative_indices_fail_before_emission_and_dynamic_indices_remain_valid() {
    let invalid = include_str!("../../../tests/fail/heap-index.gown");
    for op in ["Fix", "Remove"] {
        let src = invalid.replace("Fix", op);
        reject(&src, "E104", 6);
        reject(
            &src.replace("heap.", "queue.")
                .replace("\"container/heap\"", "queue \"container/heap\""),
            "E104",
            6,
        );
        check(
            &src.replace("h &mut heap.Interface", "h &mut heap.Interface, i int")
                .replace("h, -1", "h, i"),
        )
        .unwrap();
    }
}
