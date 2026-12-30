//! A select evaluates each communication in source order. Only the winner
//! moves a plain owner or evaluates the left side of a receive assignment.
use super::*;
use frontend::SelectCase;

enum Destination {
    Ignore,
    Declare(Vec<String>),
    Assign(Vec<Path>),
}

struct Arm {
    at: Span,
    target: Label,
    index: Option<usize>,
    receive: Option<(Ty, Destination)>,
    body: Vec<Stmt>,
}

struct Reservation {
    index: usize,
    owner: Slot,
    view: Slot,
    at: Span,
}

impl Builder<'_> {
    fn prepare_send(
        &mut self,
        expr: Expr,
        ty: Ty,
        index: usize,
        reserved: &mut Vec<Reservation>,
    ) -> Result<Operand> {
        if ty.needs_release() {
            if let Value::Read(Path {
                name,
                part: Part::Whole,
            }) = &expr.kind
            {
                if let Some(&owner) = self.vars.get(name) {
                    let local = &self.out.locals[owner];
                    if local.ty == ty && local.mode == Mode::Value {
                        self.available(owner, expr.at)?;
                        let view =
                            self.inline_view(Place::local(owner), ty, None, Mode::Shared, expr.at);
                        reserved.push(Reservation {
                            index,
                            owner,
                            view,
                            at: expr.at,
                        });
                        // The last use of this shared loan comes after all case
                        // expressions. No later case can replace or move it.
                        return Ok(Operand::Nil);
                    }
                }
            }
        }
        self.transfer_value(expr, ty)
    }

    fn prepare_case(
        &mut self,
        stmt: Stmt,
        choices: &mut Vec<Choice>,
        reserved: &mut Vec<Reservation>,
    ) -> Result<Option<(Ty, Destination)>> {
        let (expr, dst) = match stmt.kind {
            Statement::Send(channel, arrow, message) => {
                let (handle, channel) = self.channel_operand(channel, arrow, true)?;
                let ty = channel.message.ty();
                let x = self.prepare_send(message, ty, choices.len(), reserved)?;
                choices.push(Choice {
                    at: arrow,
                    handle,
                    ty,
                    send: Some(x),
                });
                return Ok(None);
            }
            Statement::Eval(e) => (e, Destination::Ignore),
            Statement::Let(name, e) => (e, Destination::Declare(vec![name])),
            Statement::Unpack(names, e) => (e, Destination::Declare(names)),
            Statement::Assign(path, e) => (e, Destination::Assign(vec![path])),
            Statement::Multi(paths, mut expressions) => {
                (expressions.remove(0), Destination::Assign(paths))
            }
            _ => unreachable!("the parser checks select communications"),
        };
        let Value::Receive(channel) = expr.kind else {unreachable!()};
        let (handle, channel) = self.channel_operand(*channel, expr.at, false)?;
        let ty = channel.message.ty();
        choices.push(Choice {
            at: expr.at,
            handle,
            ty,
            send: None,
        });
        Ok(Some((ty, dst)))
    }

    fn receive_selected(&mut self, at: Span, index: usize, ty: Ty, dst: Destination) -> Result<()> {
        let (value, ok) = (self.temp(), self.temp());
        self.emit(at, Action::Selected(value, ok, index, ty));
        let results = [(value, ty), (ok, Ty::Bool)];
        match dst {
            Destination::Ignore => {
                if ty.needs_release() {
                    self.emit(at, Action::Discard(value, ty));
                }
            }
            Destination::Declare(names) => {
                if names.iter().all(|n| n == "_") {
                    return Err(at.error("E101", "a receive declaration needs a new name"));
                }
                for (name, (t, kind)) in names.into_iter().zip(results) {
                    if name == "_" {
                        if kind.needs_release() {
                            self.emit(at, Action::Discard(t, kind));
                        }
                    } else {
                        let s = self.declare(name, kind, Mode::Value, at)?;
                        self.emit(at, Action::Store(Place::local(s), Operand::Temp(t)));
                    }
                }
            }
            Destination::Assign(paths) => {
                let mut stores = vec![];
                for (path, (t, kind)) in paths.into_iter().zip(results) {
                    let p = self.writable(path, at)?;
                    if self.out.ty(p) != kind {
                        return Err(at.error("E102", "receive assignment type mismatch"));
                    }
                    if p.index.is_none() {
                        self.available(p.slot, at)?;
                    }
                    if kind.needs_release()
                        && self.out.locals[p.slot].mode != Mode::Value
                        && !matches!(self.out.locals[p.slot].ty, Ty::OwnedRecord(..))
                    {
                        return Err(at.error("E102", "only an owner can replace the collection"));
                    }
                    stores.push((p, t, kind));
                }
                for (p, t, kind) in stores {
                    if kind.needs_release() {
                        self.emit(at, Action::Release(p));
                    }
                    self.emit(at, Action::Store(p, Operand::Temp(t)));
                }
            }
        }
        Ok(())
    }

    pub(super) fn select(&mut self, at: Span, cases: Vec<SelectCase>) -> Result<bool> {
        if self.table.options.profile != Profile::Std {
            return Err(at.error("E302", "select requires the std profile"));
        }
        let mut choices = Vec::new();
        let mut reserved = Vec::new();
        let mut temporaries = Vec::new();
        let mut arms = Vec::new();
        let mut default = None;
        for case in cases {
            let target = self.label();
            let (index, receive) = if let Some(stmt) = case.comm {
                let index = choices.len();
                let receive = self.prepare_case(stmt, &mut choices, &mut reserved)?;
                let choice = &choices[index];
                if let Some(Operand::Temp(t)) = choice.send {
                    if choice.ty.needs_release() {
                        temporaries.push((index, t, choice.ty));
                    }
                }
                (Some(index), receive)
            } else {
                default = Some(target);
                (None, None)
            };
            arms.push(Arm {
                at: case.at,
                target,
                index,
                receive,
                body: case.body,
            });
        }
        for r in &reserved {
            choices[r.index].send = Some(self.load(Place::local(r.view), r.at));
        }
        let selected = self.temp();
        if arms.is_empty() {
            let wait = self.label();
            self.emit(at, Action::Jump(wait));
            self.emit(at, Action::Label(wait));
            self.emit(at, Action::Select(selected, choices, false));
            self.emit(at, Action::Jump(wait));
            return Ok(true);
        }
        self.emit(at, Action::Select(selected, choices, default.is_some()));
        let fallback = default.unwrap_or_else(|| arms.last().unwrap().target);
        for arm in &arms {
            if arm.target != fallback {
                let index = arm.index.unwrap();
                let yes = self.compute(
                    arm.at,
                    Op::Eq,
                    Operand::Temp(selected),
                    Operand::Literal(index as i64),
                    Ty::Int,
                );
                let next = self.label();
                self.emit(arm.at, Action::Branch(yes, arm.target, next));
                self.emit(arm.at, Action::Label(next));
            }
        }
        self.emit(at, Action::Jump(fallback));

        let join = self.label();
        let start = self.out.locals.len();
        self.push_control(None, join);
        let mut reaches_join = false;
        for arm in arms {
            let pos = arm.at;
            self.emit(pos, Action::Label(arm.target));
            for r in &reserved {
                if arm.index == Some(r.index) {
                    let consumed = self.temp();
                    self.emit(r.at, Action::Move(consumed, r.owner));
                }
            }
            for &(index, t, ty) in temporaries.iter().rev() {
                if arm.index != Some(index) {
                    self.emit(pos, Action::Discard(t, ty));
                }
            }
            if let Some((ty, dst)) = arm.receive {
                self.receive_selected(pos, arm.index.unwrap(), ty, dst)?;
            }
            if !self.block(arm.body)? {
                self.release_from(start, pos);
                self.emit(pos, Action::Jump(join));
                reaches_join = true;
            }
            self.vars.retain(|_, s| *s < start);
        }
        reaches_join |= self.controls.pop().unwrap().has_break;
        if reaches_join {
            self.emit(at, Action::Label(join));
        }
        Ok(!reaches_join)
    }
}
