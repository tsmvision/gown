//! A queue slot can hold a scalar, an owning descriptor or an entire record.
//! Reserve one scratch slot per function: all communication instructions
//! finish before the next instruction, including when a worker blocks.
use super::*;
use crate::Message;

pub(super) fn reserve(out: &mut String, f: &Function) {
    let words = f
        .code
        .iter()
        .filter_map(|i| match i.op {
            Action::Send(_, _, t) | Action::Receive(_, _, _, t) => {
                Some(Message::from_ty(t).unwrap().words(&f.record_fields))
            }
            _ => None,
        })
        .max();
    if let Some(words) = words {
        writeln!(out, "  %message = alloca [{words} x i64], align 8").unwrap();
    }
}

pub(super) fn make(
    header: &mut String,
    f: &Function,
    t: Temp,
    n: &Operand,
    message: Message,
) -> String {
    let kind = message.ty();
    let words = message.words(&f.record_fields);
    let drop = if kind.needs_release() {
        let name = format!("@chan.drop.{}.{t}", f.name);
        writeln!(header, "define internal void {name}(ptr %slot) {{\nentry:").unwrap();
        writeln!(header, "  %item = load {}, ptr %slot, align 8", ty(kind)).unwrap();
        writeln!(header, "  {}\n  ret void\n}}", drop_value(kind, "%item", 0)).unwrap();
        name
    } else {
        "null".to_owned()
    };
    format!(
        "%t{t} = call ptr @chan.make(i64 {}, i64 {words}, ptr {drop})",
        value(n)
    )
}

pub(super) fn send(handle: &Operand, x: &Operand, kind: Ty) -> String {
    format!(
        "store {} {}, ptr %message, align 8\n  call void @chan.send(ptr {}, ptr %message)",
        ty(kind),
        value(x),
        value(handle)
    )
}

pub(super) fn receive(t: Temp, ok: Temp, handle: &Operand, kind: Ty) -> String {
    let field = ty(kind);
    // A drained receive does not write a slot. Start it with the type's
    // inactive zero value, even when a previous receive owned a resource.
    format!("store {field} zeroinitializer, ptr %message, align 8\n  %t{ok} = call i64 @chan.receive(ptr {}, ptr %message)\n  %t{t} = load {field}, ptr %message, align 8", value(handle))
}
