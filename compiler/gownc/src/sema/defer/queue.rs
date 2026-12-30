//! A registration in a nested block can run zero or many times. Move the
//! checked values into a packet and generate a private, result-free caller.
use super::*;

struct Packet {
    at: Span,
    args: Vec<(Operand, Ty)>,
    body: Function,
}

impl Packet {
    fn emit(&mut self, op: Action) {
        self.body.code.push(Instruction { at: self.at, op });
    }

    fn field(&mut self, value: Operand, ty: Ty) -> Place {
        let s = self.args.len();
        self.args.push((value, ty));
        self.body.locals.push(Local {
            name: format!("$arg{s}"),
            at: self.at,
            ty,
            mode: Mode::Value,
        });
        self.body.params += 1;
        Place::local(s)
    }

    fn take(&mut self, value: Operand, ty: Ty) -> Operand {
        let p = self.field(value, ty);
        let t = p.slot;
        if ty.needs_release() {
            self.emit(Action::Move(t, p.slot));
        } else {
            self.emit(Action::Load(t, p));
        }
        Operand::Temp(t)
    }

    fn call(&mut self, name: String, mut args: Vec<Argument>, results: Vec<Ty>) -> Result<()> {
        for arg in &mut args {
            match arg {
                Argument::Value(x, t, _) => *x = self.take(*x, *t),
                Argument::Borrow(_, _, pos) | Argument::Forward(_, pos) => {
                    return Err(pos
                        .error("E206", "a nested deferred call cannot retain a borrow")
                        .help(
                            "pass an owned value or register the call in the outer function block",
                        ));
                }
                Argument::Function(_) | Argument::Text(_) | Argument::StaticString(_) => (),
            }
        }
        let dst = results
            .into_iter()
            .enumerate()
            .map(|(i, t)| (self.args.len() + i, t))
            .collect::<Vec<_>>();
        self.emit(Action::Call(dst.clone(), name, args));
        for (temp, ty) in dst.into_iter().rev() {
            if ty.needs_release() {
                self.emit(Action::Discard(temp, ty));
            }
        }
        Ok(())
    }
}

impl Builder<'_> {
    pub(in crate::sema) fn queue_deferred(&mut self, at: Span) -> Result<()> {
        let (op, _) = self.deferred.pop().expect("checked registration");
        if matches!(op, Deferred::Release(_)) {
            return Err(at
                .error(
                    "E206",
                    "register reserved cleanup in the outer function block",
                )
                .help("use a helper function for a conditional or repeated owner"));
        }
        self.table.require_alloc(at)?;
        let name = format!("queued.{}.{}", self.out.name, self.out.code.len());
        let mut packet = Packet {
            at,
            args: vec![],
            body: Function {
                record_fields: self.table.record_fields.clone(),
                name: name.clone(),
                linkage: Linkage::Internal,
                is_cleanup: false,
                params: 0,
                ret: vec![],
                locals: vec![],
                code: vec![],
            },
        };
        match op {
            Deferred::Release(_) => unreachable!(),
            Deferred::Print(x, _) | Deferred::Error(x) => {
                let is_error = matches!(op, Deferred::Error(_));
                let value = packet.take(x, if is_error { Ty::Error } else { Ty::INT });
                packet.emit(if is_error {
                    Action::PrintError(value)
                } else {
                    Action::Print(value, matches!(op, Deferred::Print(_, true)))
                });
            }
            Deferred::Text(text) => packet.emit(Action::Text(text)),
            Deferred::String(p) => {
                if self.out.locals[p.slot].mode != Mode::Value {
                    return Err(at.error("E206","a nested deferred print cannot retain a borrowed string")
                        .help("supply an owned result or register the call in the outer function block"));
                }
                let t = self.temp();
                self.emit(at, Action::Move(t, p.slot));
                let param = packet.field(Operand::Temp(t), Ty::String);
                packet.emit(Action::PrintString(param));
                packet.emit(Action::Release(param));
            }
            Deferred::Close(x, ty) => {
                self.emit(at, Action::CheckClose(x));
                let ch = packet.take(x, ty);
                packet.emit(Action::CloseChannel(ch));
            }
            Deferred::Call(name, args, _) if name == "context.cancel" => {
                let [Argument::Borrow(holder,_,_)] = args.as_slice() else {unreachable!()};
                let t = self.temp();
                self.emit(at, Action::Move(t, holder.slot));
                let owner = packet.field(Operand::Temp(t), Ty::Cancel);
                packet.emit(Action::Call(
                    vec![],
                    name,
                    vec![Argument::Borrow(owner, false, at)],
                ));
                packet.emit(Action::Release(owner));
            }
            Deferred::Call(target, args, results) => packet.call(target, args, results)?,
        }
        packet.emit(Action::Return(vec![]));
        self.emit(
            at,
            Action::PushDefer(self.deferred.len(), name, packet.args),
        );
        self.tasks.generated.push(packet.body);
        Ok(())
    }
}
