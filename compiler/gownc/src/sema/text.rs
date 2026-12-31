//! Operators borrow text inputs. A concatenation produces a new owner.
use super::*;

impl Builder<'_> {
    pub(super) fn text_candidate(&self, e: &Expr) -> bool {
        self.table.text(e).is_some()
            || self.string_place(e).is_some()
            || matches!(e.kind, Value::Binary(Op::Add, ..) | Value::View(..))
            || matches!(&e.kind, Value::Call(recv, name, _) if recv.is_some() || !builtin(name))
    }

    pub(super) fn text_operand(&mut self, e: Expr, temps: &mut Vec<Place>) -> Result<Argument> {
        if let Some(arg) = self.string_arg(&e) {
            return Ok(arg);
        }
        let at = e.at;
        let result = match e.kind {
            Value::Call(recv, name, args) if recv.is_some() || !builtin(&name) => {
                self.call(recv, name, args, at)?
            }
            Value::View(..) => {
                let s = self.view_slot(e, at)?;
                if self.out.locals[s].ty != Ty::String {
                    return Err(at.error("E102", "expected a string view"));
                }
                return Ok(Argument::Borrow(Place::local(s), false, at));
            }
            Value::Binary(Op::Add, ..) => {
                let (v, ty) = self.value(e)?;
                CallResult::Value(v, ty)
            }
            _ => return Err(at.error("E102", "expected a string operand")),
        };
        self.call_argument(result, at, false, temps)
    }

    pub(super) fn text_binary(
        &mut self,
        op: Op,
        x: Argument,
        rhs: Expr,
        at: Span,
        mut temps: Vec<Place>,
    ) -> Result<(Operand, Ty)> {
        self.table.require_alloc(at)?;
        let y = self.text_operand(rhs, &mut temps)?;
        if let Argument::Value(_, actual, pos) = y {
            return Err(pos.error(
                "E102",
                format!("expected 'string', got '{}'", self.type_name(actual)),
            ));
        }
        let (name, ty) = match op {
            Op::Add => ("string.concat", Ty::String),
            Op::Eq | Op::Ne => ("string.equal", Ty::Bool),
            Op::Lt | Op::Le | Op::Gt | Op::Ge => ("string.compare", Ty::INT),
            _ => return Err(at.error("E102", "unsupported string operation")),
        };
        let t = self.temp();
        self.emit(at, Action::Call(vec![(t, ty)], name.into(), vec![x, y]));
        for p in temps.into_iter().rev() {
            self.emit(at, Action::Release(p));
        }
        let value = Operand::Temp(t);
        Ok(match op {
            Op::Eq | Op::Add => (value, ty),
            Op::Ne => (
                self.compute(at, Op::Eq, value, Operand::Literal(0), Ty::Bool),
                Ty::Bool,
            ),
            _ => (
                self.compute(at, op, value, Operand::Literal(0), Ty::INT),
                Ty::Bool,
            ),
        })
    }

    pub(super) fn append_text(&mut self, place: Place, rhs: Expr, at: Span) -> Result<Operand> {
        let left = Argument::Borrow(place, false, at);
        self.text_binary(Op::Add, left, rhs, at, Vec::new())
            .map(|(v, _)| v)
    }
}
