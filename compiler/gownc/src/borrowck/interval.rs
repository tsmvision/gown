//! Relate immutable scalar arguments to a returned slice. A position is
//! always resolved in its own signature, including through local imports.
use super::*;
use crate::{Op, Ty};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Index {
    Literal(i64),
    Parameter(Slot),
}

impl Index {
    fn resolve(self, args: &[Argument], at: Span) -> Option<(Operand, Span)> {
        match self {
            Self::Literal(n) => Some((Operand::Literal(n), at)),
            Self::Parameter(slot) => match args.get(slot)? {
                Argument::Value(value, Ty::Int | Ty::Uint32, pos) => Some((*value, *pos)),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Upper<T> {
    End,
    Index(T),
    Count(T),
}

impl<T> Upper<T> {
    fn substitute<U>(self, f: impl FnOnce(T) -> Option<U>) -> Option<Upper<U>> {
        Some(match self {
            Self::End => Upper::End,
            Self::Index(x) => Upper::Index(f(x)?),
            Self::Count(x) => Upper::Count(f(x)?),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Interval {
    low: Index,
    high: Upper<Index>,
}

pub(super) struct CallSlice {
    pub(super) owner: Slot,
    pub(super) low: (Operand, Span),
    pub(super) high: Upper<(Operand, Span)>,
}

impl Interval {
    pub(super) fn resolve(self, args: &[Argument], at: Span) -> Option<CallSlice> {
        let owner = args.iter().find_map(|arg| match arg {
            Argument::Borrow(p, false, _) => Some(p.slot),
            _ => None,
        })?;
        Some(CallSlice {
            owner,
            low: self.low.resolve(args, at)?,
            high: self.high.substitute(|index| index.resolve(args, at))?,
        })
    }
}

#[derive(Clone, Copy)]
enum Expression {
    Value(Index),
    Sum(Index, Index),
}

pub(super) struct Scalars {
    stable: Vec<bool>,
    locals: Vec<Option<Expression>>,
    temps: HashMap<Temp, Expression>,
}

impl Scalars {
    pub(super) fn new(f: &Function) -> Self {
        // Count all definitions, including implicit zero initialization,
        // and treat any exclusive borrow as a possible write. A single
        // assignment from stable inputs is safe to reuse on a loop back edge.
        let mut writes = vec![0; f.locals.len()];
        writes[..f.params].fill(1);
        for inst in &f.code {
            if let Action::Zero(s) = inst.op {
                writes[s] += 1;
            }
            for (place, write) in accesses(f, &inst.op) {
                if write {
                    writes[place.slot] += 1;
                }
            }
        }
        let stable = f
            .locals
            .iter()
            .zip(writes)
            .map(|(p, n)| n == 1 && p.ty.is_integer() && p.mode == Mode::Value)
            .collect();
        let mut locals = vec![None; f.locals.len()];
        for (slot, value) in locals[..f.params].iter_mut().enumerate() {
            *value = Some(Expression::Value(Index::Parameter(slot)));
        }
        Self {
            stable,
            locals,
            temps: HashMap::new(),
        }
    }

    fn expression(&self, x: Operand) -> Option<Expression> {
        match x {
            Operand::Literal(n) => Some(Expression::Value(Index::Literal(n))),
            Operand::Temp(t) => self.temps.get(&t).copied(),
            Operand::Nil => None,
        }
    }

    fn index(&self, x: Operand) -> Option<Index> {
        match self.expression(x)? {
            Expression::Value(index) => Some(index),
            Expression::Sum(..) => None,
        }
    }

    pub(super) fn observe(&mut self, op: &Action) {
        let (t, value) = match *op {
            Action::Load(t, p) if self.stable[p.slot] => (t, self.locals[p.slot]),
            Action::Store(p, x) if self.stable[p.slot] => {
                self.locals[p.slot] = self.expression(x);
                return;
            }
            Action::ZeroExtend(t, x) => (t, self.expression(x)),
            // A uint32 sum can wrap before widening. Keep its runtime check.
            Action::Compute(t, Op::Add, x, y, Ty::Int) => (
                t,
                self.index(x)
                    .zip(self.index(y))
                    .map(|(a, b)| Expression::Sum(a, b)),
            ),
            _ => return,
        };
        if let Some(expr) = value {
            self.temps.insert(t, expr);
        }
    }

    pub(super) fn capture(&self, low: Operand, high: Option<Operand>) -> Option<Interval> {
        let low = self.index(low)?;
        let high = match high {
            None => Upper::End,
            Some(x) => match self.expression(x)? {
                Expression::Value(v) => Upper::Index(v),
                Expression::Sum(a, b) if a == low => Upper::Count(b),
                Expression::Sum(a, b) if b == low => Upper::Count(a),
                _ => return None,
            },
        };
        Some(Interval { low, high })
    }

    pub(super) fn forward(&self, range: CallSlice) -> Option<Interval> {
        let low = self.index(range.low.0)?;
        let high = range.high.substitute(|v| self.index(v.0))?;
        Some(Interval { low, high })
    }
}
