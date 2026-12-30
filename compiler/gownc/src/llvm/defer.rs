//! Store each nested registration as a typed packet. Only the callback
//! needs its layout. The per-function stack uses the common prefix.
use super::*;

pub(super) fn needed(f: &Function) -> bool {
    f.code
        .iter()
        .any(|inst| matches!(inst.op, Action::PushDefer(..)))
}

pub(super) fn push(
    header: &mut String,
    id: usize,
    level: usize,
    name: &str,
    args: &[(Operand, Ty)],
) -> String {
    let packet = format!("%defer.args.{name}");
    let mut fields = "ptr, ptr, i64".to_string();
    for (_, t) in args {
        write!(fields, ", {}", ty(*t)).unwrap();
    }
    writeln!(header, "{packet} = type {{ {fields} }}").unwrap();
    writeln!(
        header,
        "define internal void @defer.entry.{name}(ptr %p) {{\nentry:"
    )
    .unwrap();
    let mut code = format!("%defer{id} = call ptr @defer.push(ptr %deferred, i64 ptrtoint (ptr getelementptr ({packet}, ptr null, i32 1) to i64), ptr @defer.entry.{name}, i64 {level})");
    let mut params = Vec::new();
    for (i, (x, t)) in args.iter().enumerate() {
        let kind = ty(*t);
        let field = i + 3;
        write!(code,"\n  %saved{id}.{i} = getelementptr {packet}, ptr %defer{id}, i32 0, i32 {field}\n  store {kind} {}, ptr %saved{id}.{i}",value(x)).unwrap();
        writeln!(header,"  %field{i} = getelementptr {packet}, ptr %p, i32 0, i32 {field}\n  %a{i} = load {kind}, ptr %field{i}").unwrap();
        params.push(format!("{kind} %a{i}"));
    }
    writeln!(
        header,
        "  call void @gown.{name}({})\n  ret void\n}}",
        params.join(", ")
    )
    .unwrap();
    code
}
