//! Range evaluates the source once, then lends it to the loop condition.
use super::*;

impl Builder<'_> {
    fn range_source(&mut self, expr: Expr) -> Result<Slot> {
        let at = expr.at;
        match expr.kind {
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => {
                let slot = self.slot(&name, at)?;
                let ty = self.out.locals[slot].ty;
                if !matches!(
                    ty,
                    Ty::Buffer(_) | Ty::Array(..) | Ty::Owners(..) | Ty::Map(_)
                ) {
                    return Err(at.error("E102", "range expects a fixed integer array or a buffer"));
                }
                Ok(self.inline_view(Place::local(slot), ty, None, Mode::Shared, at))
            }
            Value::View(..) | Value::Call(..) => {
                let slot = self.view_slot(expr, at)?;
                if self.out.locals[slot].ty == Ty::String {
                    return Err(at.error("E102", "range expects a fixed integer array or a buffer"));
                }
                Ok(slot)
            }
            _ => Err(at
                .error(
                    "E102",
                    "range expects an array or buffer name or a shared view",
                )
                .help("bind an owned buffer to a local before iterating")),
        }
    }

    pub(super) fn range_loop(
        &mut self,
        at: Span,
        names: Vec<(Span, String)>,
        source: Expr,
        body: Vec<Stmt>,
    ) -> Result<()> {
        if !names.is_empty() && names.iter().all(|(_, name)| name == "_") {
            return Err(names[0]
                .0
                .error("E101", "range declaration needs a new name")
                .help("use 'for range' without a declaration to ignore both results"));
        }
        let start = self.out.locals.len();
        if let Value::Read(Path {
            ref name,
            part: Part::Whole,
        }) = source.kind
        {
            let s = self.slot(name, source.at)?;
            if matches!(self.out.locals[s].ty, Ty::Channel(_)) {
                return self.channel_range(at, names, source, body);
            }
        }
        let view = self.range_source(source)?;
        // The user's index is a copy. Reassigning it must not skip an element.
        let cursor = Place::local(self.out.locals.len());
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::INT,
            mode: Mode::Value,
        });
        self.emit(at, Action::Zero(cursor.slot));
        let (test, run, post, end) = (self.label(), self.label(), self.label(), self.label());
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(test));
        let index = self.load(cursor, at);
        let len = self.temp();
        // This use keeps the view live along every back edge, including
        // continue and loops which only request indices.
        self.emit(at, Action::Length(len, view, false));
        let more = self.compute(at, Op::Lt, index, Operand::Temp(len), Ty::INT);
        self.emit(at, Action::Branch(more, run, end));
        self.emit(at, Action::Label(run));
        for (i, (pos, name)) in names.into_iter().enumerate() {
            if name == "_" {
                continue;
            }
            let (value, ty) = if let Ty::Map(m) = self.out.locals[view].ty {
                let ty = if i == 0 { m.key.ty() } else { m.item.ty() };
                let t = self.temp();
                self.emit(pos, Action::MapIter(t, view, index, i == 0));
                if ty.needs_release() {
                    self.bind_entry(name, view, t, ty, pos)?;
                    continue;
                }
                (Operand::Temp(t), ty)
            } else if i == 0 {
                (index, Ty::INT)
            } else {
                let element = Place::element(view, index);
                if let Ty::Owners(k, _) = self.out.locals[view].ty {
                    let dst = self.declare(name, k.ty(), Mode::Shared, pos)?;
                    self.emit(pos, Action::Bind(dst, element, None));
                    continue;
                }
                let tmp = self.temp();
                self.emit(at, Action::RangeLoad(tmp, element));
                (Operand::Temp(tmp), self.out.ty(element))
            };
            let dst = self.declare(name, ty, Mode::Value, pos)?;
            self.emit(pos, Action::Store(Place::local(dst), value));
        }
        self.push_control(Some(post), end);
        if !self.block(body)? {
            self.emit(at, Action::Jump(post))
        }
        self.controls.pop();
        self.emit(at, Action::Label(post));
        let next = self.compute(at, Op::Add, index, Operand::Literal(1), Ty::INT);
        self.emit(at, Action::Store(cursor, next));
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(end));
        self.vars.retain(|_, s| *s < start);
        Ok(())
    }
}
