//! Sequentially consistent scalar operations from go1.27.5 sync/atomic.
//! Typed handles share one aligned payload, raw helpers borrow a scalar.
use super::ty;
use std::fmt::Write;

pub(super) fn library(out: &mut String, calls: impl Fn(&str) -> bool) {
    for kind in crate::atomic::Atomic::SCALARS {
        let word = ty(kind.scalar());
        let align = if word == "i32" { 4 } else { 8 };
        kind.operations(|name, op, method| {
            if calls(&name) {
                emit(out, &name, op, method, &word, align);
            }
        });
    }
}

fn emit(out: &mut String, name: &str, op: &str, method: bool, word: &str, align: u8) {
    let result = match op {
        "Store" => "void",
        "CompareAndSwap" => "i64",
        _ => word,
    };
    let place = if method { "slot" } else { "address" };
    write!(out, "define internal {result} @gown.{name}(ptr %{place}").unwrap();
    if op != "Load" {
        write!(out, ", {word} %arg").unwrap();
    }
    if op == "CompareAndSwap" {
        write!(out, ", {word} %new").unwrap();
    }
    out.push_str(") {\nentry:\n");
    if method {
        if op == "Load" {
            // A shared loan of an untouched local must not allocate.
            writeln!(
                out,
                "  %state = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %state, null
  br i1 %empty, label %zero, label %present
zero:
  ret {word} 0
present:"
            )
            .unwrap();
        } else {
            out.push_str("  %state = call ptr @sync.ensure(ptr %slot)\n");
        }
        out.push_str("  %address = getelementptr i64, ptr %state, i64 2\n");
    }
    match op {
        "Load" => writeln!(
            out,
            "  %v = load atomic {word}, ptr %address seq_cst, align {align}\n  ret {word} %v"
        ),
        "Store" => writeln!(
            out,
            "  store atomic {word} %arg, ptr %address seq_cst, align {align}\n  ret void"
        ),
        "CompareAndSwap" => writeln!(
            out,
            "  %pair = cmpxchg ptr %address, {word} %arg, {word} %new seq_cst seq_cst
  %success = extractvalue {{ {word}, i1 }} %pair, 1
  %ok = zext i1 %success to i64
  ret i64 %ok"
        ),
        _ => {
            let rmw = match op {
                "Swap" => "xchg",
                "Add" => "add",
                "And" => "and",
                "Or" => "or",
                _ => unreachable!(),
            };
            writeln!(
                out,
                "  %old = atomicrmw {rmw} ptr %address, {word} %arg seq_cst, align {align}"
            )
            .unwrap();
            // Go Add returns the new sum, including fixed-width wrap.
            if op == "Add" {
                writeln!(out, "  %sum = add {word} %old, %arg\n  ret {word} %sum")
            } else {
                writeln!(out, "  ret {word} %old")
            }
        }
    }
    .unwrap();
    out.push_str("}\n");
}
