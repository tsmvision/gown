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
    let mut slots = Vec::<i64>::new();
    for inst in &f.code {
        if let Action::Select(_, choices, _) = &inst.op {
            slots.resize(slots.len().max(choices.len()).max(1), 1);
            for (size, choice) in slots.iter_mut().zip(choices) {
                let message = Message::from_ty(choice.ty).unwrap();
                *size = (*size).max(message.words(&f.record_fields));
            }
        }
    }
    if !slots.is_empty() {
        writeln!(
            out,
            "  %choices = alloca [{} x %choice], align 8",
            slots.len()
        )
        .unwrap();
        for (i, size) in slots.iter().enumerate() {
            writeln!(out, "  %case{i} = alloca [{size} x i64], align 8").unwrap();
        }
    }
    if let Some(words) = words {
        writeln!(out, "  %message = alloca [{words} x i64], align 8").unwrap();
    }
}

pub(super) fn select(t: Temp, choices: &[Choice], default: bool) -> String {
    let mut code = String::new();
    for (i, c) in choices.iter().enumerate() {
        let input = c
            .send
            .as_ref()
            .map(value)
            .unwrap_or_else(|| "zeroinitializer".into());
        writeln!(code, "store {} {input}, ptr %case{i}, align 8", ty(c.ty)).unwrap();
        write!(
            code,
            "  call void @choice.init(ptr %choices, i64 {i}, ptr {}, ptr %case{i}, i64 {})\n  ",
            value(&c.handle),
            u8::from(c.send.is_some())
        )
        .unwrap();
    }
    write!(
        code,
        "%t{t} = call i64 @choice.run(ptr %choices, i64 {}, i1 {default})",
        choices.len()
    )
    .unwrap();
    code
}

pub(super) fn selected(t: Temp, ok: Temp, i: usize, kind: Ty) -> String {
    format!("%t{ok} = call i64 @choice.ok(ptr %choices, i64 {i})\n  %t{t} = load {}, ptr %case{i}, align 8", ty(kind))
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
