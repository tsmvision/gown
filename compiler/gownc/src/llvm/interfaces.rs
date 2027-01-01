//! A borrowed receiver followed by the checked method pointers in name order.
use super::*;

pub(super) fn reserve(out: &mut String, f: &Function, addr: &mut [String]) {
    for (id, inst) in f.code.iter().enumerate() {
        if let Action::Call(_, name, args) = &inst.op {
            if matches!(name.as_str(), "io.MultiReader" | "io.MultiWriter") {
                writeln!(
                    out,
                    "  %streams{id} = alloca [{} x ptr], align 8",
                    args.len().max(1)
                )
                .unwrap();
            }
        }
        if let Action::Interface(dst, _, methods) = &inst.op {
            writeln!(
                out,
                "  %iface{dst} = alloca [{} x ptr], align 8",
                methods.len() + 1
            )
            .unwrap();
            addr[*dst] = format!("%iface{dst}");
        }
    }
}

pub(super) fn bind(dst: Slot, source: &str, methods: &[MethodRef]) -> String {
    let mut code = String::new();
    let object = if matches!(methods.first(), Some(MethodRef::Project(_))) {
        write!(
            code,
            "%iface.base{dst} = load ptr, ptr {source}, align 8\n  "
        )
        .unwrap();
        format!("%iface.base{dst}")
    } else {
        source.to_owned()
    };
    write!(code, "store ptr {object}, ptr %iface{dst}, align 8").unwrap();
    for (i, m) in methods.iter().enumerate() {
        let symbol = match m {
            MethodRef::Direct(name) => format!("@gown.{name}"),
            MethodRef::Project(from) => {
                write!(code,"\n  %iface.from{dst}.{i} = getelementptr ptr, ptr {source}, i64 {}\n  %iface.value{dst}.{i} = load ptr, ptr %iface.from{dst}.{i}, align 8",from+1).unwrap();
                format!("%iface.value{dst}.{i}")
            }
        };
        write!(code,"\n  %iface.to{dst}.{i} = getelementptr ptr, ptr %iface{dst}, i64 {}\n  store ptr {symbol}, ptr %iface.to{dst}.{i}, align 8",i+1).unwrap();
    }
    code
}

pub(super) fn index(name: &str) -> Option<usize> {
    name.strip_prefix("method.interface.")?
        .split_once('.')?
        .1
        .parse()
        .ok()
}

pub(super) fn target(out: &mut String, id: usize, base: &str, index: usize) {
    writeln!(out,"  %iface.object{id} = load ptr, ptr {base}, align 8\n  %iface.slot{id} = getelementptr ptr, ptr {base}, i64 {}\n  %iface.method{id} = load ptr, ptr %iface.slot{id}, align 8",index+1).unwrap();
}

// The interface descriptors and pointer list live in the caller. Reuse
// each call site's storage even when the constructor runs inside a loop.
pub(super) fn bind_streams(
    id: usize,
    result: Temp,
    args: &[Argument],
    ptr: &mut impl FnMut(Place) -> String,
) -> String {
    let mut code = String::new();
    for (index, arg) in args.iter().enumerate() {
        let Argument::Borrow(p, true, _) = arg else { unreachable!() };
        write!(code,"%stream{id}.{index} = getelementptr ptr, ptr %streams{id}, i64 {index}\n  store ptr {}, ptr %stream{id}.{index}, align 8\n  ", ptr(*p)).unwrap();
    }
    write!(code,"%head{id} = insertvalue %io.multi zeroinitializer, ptr %streams{id}, 0\n  %t{result} = insertvalue %io.multi %head{id}, i64 {}, 1", args.len()).unwrap();
    code
}
