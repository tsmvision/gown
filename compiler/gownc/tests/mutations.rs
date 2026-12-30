//! A small, deterministic corpus. Both entry points must agree on all mutations.
use gownc::{check, emit_llvm};

fn compare(source: &str) {
    match (check(source), emit_llvm(source)) {
        (Ok(()), Ok(_)) => {}
        (Err(a), Err(b)) => {
            assert_eq!(a.to_string(), b.to_string(), "{source}");
            assert!(a.span.line > 0 && a.span.column > 0);
        }
        _ => panic!("inconsistent compiler results on {source:?}"),
    }
}

#[test]
fn deterministic_mutations() {
    let mut state = 713_u32;
    let mut pick = |n: usize| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        state as usize % n
    };
    let changes = [
        "", "\r\n", "&&", "||", "&mut ", "}", "[]", "λ", "\"", "!", "//", "[:]", ",", "0", "\0",
    ];
    for source in [
        include_str!("../../../examples/short-circuit.gown"),
        include_str!("../../../examples/arrays.gown"),
        include_str!("../../../examples/fields.gown"),
        include_str!("../../../examples/buffers.gown"),
        include_str!("../../../examples/packages.gown"),
        include_str!("../../../examples/maps.gown"),
        include_str!("../../../examples/views.gown"),
        include_str!("../../../examples/generic-borrows.gown"),
        include_str!("../../../examples/file-record.gown"),
        include_str!("../../../examples/imports.gown"),
        include_str!("../../../examples/callbacks.gown"),
        include_str!("../../../examples/http.gown"),
        include_str!("../../../examples/sql.gown"),
        include_str!("../../../tests/fail/writer-escape.gown"),
        include_str!("../../../tests/pass/uint32.gown"),
        include_str!("../../../tests/pass/utf8.gown"),
    ] {
        let cuts = source
            .char_indices()
            .map(|(i, _)| i)
            .chain([source.len()])
            .collect::<Vec<_>>();
        for i in 0..256 {
            let mut s = source.to_string();
            let a = pick(cuts.len());
            if i % 5 == 0 {
                s.truncate(cuts[a]);
            } else {
                let b = (a + pick(6)).min(cuts.len() - 1);
                s.replace_range(cuts[a]..cuts[b], changes[pick(changes.len())]);
            }
            compare(&s);
        }
    }
    for (a, b) in [("(", ")"), ("!", ""), ("1+", ""), ("a[", "]")] {
        compare(&format!(
            "package main\nfunc main(){{ println({}1{}) }}",
            a.repeat(512),
            b.repeat(512)
        ));
    }
}
