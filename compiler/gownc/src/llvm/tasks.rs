//! The launcher and the platform entry point agree on one typed packet per
//! worker signature. Only the entry point depends on the host thread ABI.
use super::*;
use std::collections::HashSet;

pub(super) fn targets(fs: &[Function]) -> HashSet<&str> {
    fs.iter()
        .flat_map(|f| &f.code)
        .filter_map(|i| match &i.op {
            Action::Launch(name, _) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn launch(name: &str, args: &[(Operand, Ty)]) -> String {
    let params = args
        .iter()
        .map(|(x, t)| format!("{} {}", ty(*t), value(x)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("call void @task.launch.{name}({params})")
}

pub(super) fn runtime(
    out: &mut String,
    fs: &[Function],
    workers: &HashSet<&str>,
    abi: &BoolAbi<'_>,
) {
    out.push_str(if cfg!(windows) {
        include_str!("threads-windows.ll")
    } else {
        include_str!("threads-posix.ll")
    });
    for f in fs.iter().filter(|f| workers.contains(f.name.as_str())) {
        let name = &f.name;
        let fields: Vec<_> = f.locals[..f.params].iter().map(|l| ty(l.ty)).collect();
        let params = fields
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{t} %a{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let packet = format!("%task.args.{name}");
        writeln!(out, "{packet} = type {{ {} }}", fields.join(", ")).unwrap();
        writeln!(
            out,
            "define internal void @task.launch.{name}({params}) {{\nentry:"
        )
        .unwrap();
        // LLVM computes padding for the target. The caller never touches a
        // packet after publication, even when the worker finishes first.
        writeln!(
            out,
            "  %size = ptrtoint ptr getelementptr ({packet}, ptr null, i32 1) to i64"
        )
        .unwrap();
        writeln!(
            out,
            "  %buffer = call %buf @buf.make(i64 %size, i64 %size, i64 1)"
        )
        .unwrap();
        writeln!(out, "  %p = extractvalue %buf %buffer, 0").unwrap();
        let field =
            |i: usize| format!("  %field{i} = getelementptr {packet}, ptr %p, i32 0, i32 {i}");
        for (i, t) in fields.iter().enumerate() {
            writeln!(out, "{}\n  store {t} %a{i}, ptr %field{i}", field(i)).unwrap();
        }
        writeln!(
            out,
            "  call void @task.start(ptr @task.entry.{name}, ptr %p)\n  ret void\n}}"
        )
        .unwrap();

        let (thread_ty, zero) = if cfg!(windows) {
            ("i32", "0")
        } else {
            ("ptr", "null")
        };
        writeln!(
            out,
            "define internal {thread_ty} @task.entry.{name}(ptr %p) {{\nentry:"
        )
        .unwrap();
        let mut args = Vec::new();
        for (i, t) in fields.iter().enumerate() {
            writeln!(out, "{}\n  %a{i} = load {t}, ptr %field{i}", field(i)).unwrap();
            if f.locals[i].ty == Ty::Bool && abi.takes_i1(name) {
                writeln!(out, "  %flag{i} = icmp ne i64 %a{i}, 0").unwrap();
                args.push(format!("{} %flag{i}", abi.param));
            } else {
                args.push(format!("{t} %a{i}"));
            }
        }
        writeln!(out, "  %packet = insertvalue %buf zeroinitializer, ptr %p, 0\n  call void @buf.drop(%buf %packet)").unwrap();
        let result = if abi.returns_i1(name) {
            abi.result.to_owned()
        } else {
            result_type(&f.ret)
        };
        let bind = if f.ret.is_empty() { "" } else { "%result = " };
        writeln!(
            out,
            "  {bind}call {result} @gown.{name}({})",
            args.join(", ")
        )
        .unwrap();
        for (i, &kind) in f.ret.iter().enumerate().filter(|(_, t)| t.needs_release()) {
            let item = if f.ret.len() == 1 {
                "%result".to_owned()
            } else {
                writeln!(out, "  %item{i} = extractvalue {result} %result, {i}").unwrap();
                format!("%item{i}")
            };
            writeln!(out, "  {}", drop_value(kind, &item, i)).unwrap();
        }
        writeln!(out, "  ret {thread_ty} {zero}\n}}").unwrap();
    }
}
