//! Host-only LLVM IR using opaque pointers and the C ABI for console output.
use crate::mir::*;
use crate::{Op, Ty};
use std::fmt::Write;

fn value(v: &Operand) -> String {
    match v {
        Operand::Temp(t) => format!("%t{t}"),
        Operand::Literal(n) => n.to_string(),
    }
}
fn ty(t: Ty) -> &'static str {
    match t {
        Ty::Int => "i64",
        Ty::Unit => "void",
        Ty::Shared | Ty::Unique => "ptr",
    }
}
fn signature(f: &Function) -> String {
    if f.name == "main" {
        return "i32 @main()".into();
    }
    let params = f.locals[..f.params]
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{} %a{i}", ty(s.ty)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("internal {} @gown.{}({params})", ty(f.ret), f.name)
}
pub(crate) fn module(fs: &[Function]) -> String {
    let mut header=String::from(
        "; Gown host module\ndeclare i32 @printf(ptr, ...)\ndeclare i32 @puts(ptr)\n@.decimal = private constant [6 x i8] c\"%lld\\0A\\00\"\n"
    );
    let mut out = String::new();
    let mut seq = 0;
    for f in fs {
        writeln!(out, "\ndefine {} {{\nentry:", signature(f)).unwrap();
        let mut addr = Vec::new();
        for (i, l) in f.locals.iter().enumerate() {
            if l.ty == Ty::Int {
                writeln!(out, "  %s{i} = alloca i64, align 8").unwrap();
                if i < f.params {
                    writeln!(out, "  store i64 %a{i}, ptr %s{i}, align 8").unwrap();
                }
                addr.push(format!("%s{i}"));
            } else {
                addr.push(format!("%a{i}"))
            }
        }
        for inst in &f.code {
            let line = match &inst.op {
                Action::Bind(dst, src) => {
                    addr[*dst] = addr[*src].clone();
                    continue;
                }
                Action::Load(t, s) => format!("%t{t} = load i64, ptr {}, align 8", addr[*s]),
                Action::Store(s, x) => format!("store i64 {}, ptr {}, align 8", value(x), addr[*s]),
                Action::Compute(t, op, x, y) => {
                    let name = match op {
                        Op::Add => "add",
                        Op::Sub => "sub",
                        Op::Mul => "mul",
                    };
                    format!("%t{t} = {name} i64 {}, {}", value(x), value(y))
                }
                Action::Call(dst, name, args) => {
                    let params = args
                        .iter()
                        .map(|a| match a {
                            Argument::Value(x) => format!("i64 {}", value(x)),
                            Argument::Borrow(s, _) => format!("ptr {}", addr[*s]),
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let call = match dst {
                        Some(t) => format!("%t{t} = call i64"),
                        None => "call void".into(),
                    };
                    format!("{call} @gown.{name}({params})")
                }
                Action::Print(x) => format!(
                    "call i32 (ptr, ...) @printf(ptr @.decimal, i64 {})",
                    value(x)
                ),
                Action::Text(text) => {
                    let mut escaped = String::new();
                    for b in text.bytes() {
                        write!(escaped, "\\{b:02X}").unwrap();
                    }
                    writeln!(
                        header,
                        "@.text{seq} = private constant [{} x i8] c\"{escaped}\\00\"",
                        text.len() + 1
                    )
                    .unwrap();
                    let instr = format!("call i32 @puts(ptr @.text{seq})");
                    seq += 1;
                    instr
                }
                Action::Return(Some(x)) => format!("ret i64 {}", value(x)),
                Action::Return(None) if f.name == "main" => "ret i32 0".into(),
                Action::Return(None) => "ret void".into(),
            };
            writeln!(out, "  {line}").unwrap();
        }
        out.push_str("}\n");
    }
    header + &out
}
