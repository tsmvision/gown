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
                let Ty::Buffer(kind) = self.out.locals[slot].ty else {
                    return Err(at.error("E102", "range expects an integer or byte buffer"));
                };
                Ok(self.inline_view(Place::local(slot), kind, None, at))
            }
            Value::View(_) | Value::Call(..) => self.view_slot(expr, at),
            _ => Err(at
                .error("E102", "range expects a buffer name or a shared view")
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
        let view = self.range_source(source)?;
        // The user's index is a copy. Reassigning it must not skip an element.
        let cursor = Place::local(self.out.locals.len());
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::Int,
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
        let more = self.compute(at, Op::Lt, index, Operand::Temp(len), Ty::Int);
        self.emit(at, Action::Branch(more, run, end));
        self.emit(at, Action::Label(run));
        for (i, (pos, name)) in names.into_iter().enumerate() {
            if name == "_" {
                continue;
            }
            let dst = self.declare(name, Ty::Int, Mode::Value, pos)?;
            let value = if i == 0 {
                index
            } else {
                let tmp = self.temp();
                self.emit(at, Action::RangeLoad(tmp, Place::element(view, index)));
                Operand::Temp(tmp)
            };
            self.emit(pos, Action::Store(Place::local(dst), value));
        }
        self.loops.push((post, end, self.out.locals.len()));
        if !self.block(body)? {
            self.emit(at, Action::Jump(post))
        }
        self.loops.pop();
        self.emit(at, Action::Label(post));
        let next = self.compute(at, Op::Add, index, Operand::Literal(1), Ty::Int);
        self.emit(at, Action::Store(cursor, next));
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(end));
        self.vars.retain(|_, s| *s < start);
        Ok(())
    }
}
