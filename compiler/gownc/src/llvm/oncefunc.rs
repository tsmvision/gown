// Copyright 2022 The Go Authors. All rights reserved.
// Adapted from go1.27.5 src/sync/oncefunc.go.
// See scheduler/LICENSE and PATENTS.
use super::*;

// Every handle stores its own entry points. Callers with the same
// result types need not know which initializer produced the handle.
pub(super) fn wrappers(out: &mut String, functions: &[Function], abi: &BoolAbi<'_>) {
    let mut requested = std::collections::HashSet::new();
    for inst in functions.iter().flat_map(|f| &f.code) {
        if let Action::Call(_, name, args) = &inst.op {
            if name == "sync.onceNew" {
                let Argument::Function(f)=&args[0] else { unreachable!() };
                requested.insert(f.as_str());
            }
        }
    }
    for f in functions {
        if requested.remove(f.name.as_str()) {
            adapter(out, f, abi);
        }
    }
    debug_assert!(requested.is_empty(), "unresolved Once initializer");
}

fn adapter(out: &mut String, f: &Function, abi: &BoolAbi<'_>) {
    let name = &f.name;
    let packet = format!("%once.packet.{name}");
    let captures = &f.locals[..f.params];
    let ret = result_type(&f.ret);
    let cached = if f.ret.is_empty() { "i8" } else { &ret };
    let mut layout = format!("i64, ptr, i64, ptr, {cached}");
    let mut params = String::new();
    let mut init = String::new();
    let mut drop = String::new();
    let mut load = String::new();
    let mut args = vec![];
    for (i, local) in captures.iter().enumerate() {
        let kind = ty(local.ty);
        write!(layout, ", {kind}").unwrap();
        write!(params, ", {kind} %a{i}").unwrap();
        let field = format!(
            "  %field{i} = getelementptr {packet}, ptr %p, i32 0, i32 {}",
            i + 5
        );
        writeln!(init, "{field}\n  store {kind} %a{i}, ptr %field{i}").unwrap();
        let read = format!("{field}\n  %v{i} = load {kind}, ptr %field{i}\n");
        load.push_str(&read);
        if local.ty == Ty::Bool && abi.takes_i1(name) {
            writeln!(load, "  %bit{i} = trunc i64 %v{i} to i1").unwrap();
            args.push(format!("{} %bit{i}", abi.param));
        } else {
            args.push(format!("{kind} %v{i}"));
        }
        if local.ty.needs_release() {
            let release = drop_value(local.ty, &format!("%v{i}"), i);
            drop.insert_str(0, &format!("{read}  {release}\n"));
        }
    }
    let args = args.join(", ");
    writeln!(
        out,
        "{packet} = type {{ {layout} }}
define internal ptr @once.make.{name}(ptr %initializer{params}) {{
  %size = ptrtoint ptr getelementptr ({packet}, ptr null, i32 1) to i64
  %memory = call %buf @buf.make(i64 %size, i64 %size, i64 1)
  %p = extractvalue %buf %memory, 0
  store i64 1, ptr %p, align 8
  %destroy = getelementptr {packet}, ptr %p, i32 0, i32 1
  store ptr @once.drop.{name}, ptr %destroy
  %entry = getelementptr {packet}, ptr %p, i32 0, i32 3
  store ptr @once.invoke.{name}, ptr %entry
{init}  ret ptr %p
}}
define internal void @once.drop.{name}(ptr %p) {{
{drop}  ret void
}}
define internal {ret} @once.invoke.{name}(ptr %slot) {{
  %p = load ptr, ptr %slot, align 8
  %cache = getelementptr {packet}, ptr %p, i32 0, i32 4
  %first = call i64 @gown.sync.onceEnter(ptr %slot)
  %won = icmp ne i64 %first, 0
  br i1 %won, label %run, label %done
run:
{load}"
    )
    .unwrap();
    if f.ret.is_empty() {
        writeln!(out, "  call void @gown.{name}({args})").unwrap();
    } else if abi.returns_i1(name) {
        writeln!(out,"  %bit = call {} @gown.{name}({args})\n  %value = zext i1 %bit to i64\n  store i64 %value, ptr %cache",abi.result).unwrap();
    } else {
        writeln!(
            out,
            "  %value = call {ret} @gown.{name}({args})\n  store {ret} %value, ptr %cache"
        )
        .unwrap();
    }
    out.push_str("  call void @gown.sync.onceDone(ptr %slot)\n  br label %done\ndone:\n");
    if f.ret.is_empty() {
        out.push_str("  ret void\n}\n");
    } else {
        writeln!(
            out,
            "  %result = load {ret}, ptr %cache\n  ret {ret} %result\n}}"
        )
        .unwrap();
    }
}
