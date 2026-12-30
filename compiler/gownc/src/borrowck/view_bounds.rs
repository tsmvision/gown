//! Express a view result relative to its one surviving borrowed input.
//! Unknown dimensions remain checked by the runtime.
use super::*;
use crate::{Op, Ty};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Length {
    Fixed(i64),
    ShorterBy(i64),
}

impl Length {
    fn shorten(self, amount: i64) -> Option<Self> {
        match self {
            Self::Fixed(n) => n.checked_sub(amount).filter(|&n| n >= 0).map(Self::Fixed),
            Self::ShorterBy(n) => n.checked_add(amount).map(Self::ShorterBy),
        }
    }
}

// Offsets are always nonnegative. A suffix can have a known length
// even when the caller cannot determine its capacity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Start {
    Front(i64),
    Back(i64),
}

// References to scalar arguments are valid in just one signature.
// Resolve them at each call and rebuild them in a forwarder's scope.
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
struct Interval {
    low: Index,
    // None denotes the input length, never an unknown upper endpoint.
    high: Option<Index>,
}

pub(super) struct CallSlice {
    pub(super) owner: Slot,
    pub(super) low: (Operand, Span),
    pub(super) high: Option<(Operand, Span)>,
}

impl Interval {
    fn capture(
        low: Operand,
        high: Option<Operand>,
        parameters: &HashMap<Temp, Slot>,
    ) -> Option<Self> {
        let index = |operand| match operand {
            Operand::Literal(n) => Some(Index::Literal(n)),
            Operand::Temp(t) => parameters.get(&t).copied().map(Index::Parameter),
            Operand::Nil => None,
        };
        Some(Self {
            low: index(low)?,
            high: match high {
                Some(value) => Some(index(value)?),
                None => None,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ViewBounds {
    start: Option<Start>,
    pub(super) length: Option<Length>,
    // None marks an unresolved call, including recursive cycles. Do not
    // feed ever larger minimums back into a cycle on the worklist.
    minimum: Option<i64>,
    interval: Option<Interval>,
}

impl ViewBounds {
    pub(super) const FULL: Self = Self {
        start: Some(Start::Front(0)),
        length: Some(Length::ShorterBy(0)),
        minimum: Some(0),
        interval: None,
    };

    pub(super) fn skip(self, len: Option<i64>) -> Option<i64> {
        match self.start? {
            Start::Front(n) => Some(n),
            Start::Back(n) => len?.checked_sub(n).filter(|&x| x >= 0),
        }
    }

    pub(super) fn interval(self, args: &[Argument], at: Span) -> Option<CallSlice> {
        let interval = self.interval?;
        let owner = args.iter().find_map(|arg| match arg {
            Argument::Borrow(p, false, _) => Some(p.slot),
            _ => None,
        })?;
        let high = match interval.high {
            Some(index) => Some(index.resolve(args, at)?),
            None => None,
        };
        Some(CallSlice {
            owner,
            low: interval.low.resolve(args, at)?,
            high,
        })
    }

    pub(super) fn suffix(skip: i64) -> Self {
        Self {
            start: Some(Start::Front(skip)),
            length: Some(Length::ShorterBy(skip)),
            minimum: Some(skip),
            interval: None,
        }
    }

    pub(super) fn required(self) -> i64 {
        let (skip, minimum) = match self.start {
            Some(Start::Front(n)) => (n, n),
            Some(Start::Back(n)) => (0, n),
            None => (0, 0),
        };
        let minimum = minimum.max(self.minimum.unwrap_or(0));
        match self.length {
            Some(Length::Fixed(n)) => minimum.max(skip.saturating_add(n)),
            Some(Length::ShorterBy(n)) => minimum.max(n),
            None => minimum,
        }
    }

    fn advance(self, n: i64) -> Option<Start> {
        match self.start? {
            Start::Front(m) => m.checked_add(n).map(Start::Front),
            Start::Back(m) => m.checked_sub(n).filter(|&v| v >= 0).map(Start::Back),
        }
    }

    fn nested_start(self, child: Start) -> Option<Start> {
        let n = match child {
            Start::Front(n) => return self.advance(n),
            Start::Back(n) => n,
        };
        match self.length? {
            Length::Fixed(k) if k >= n => self.advance(k - n),
            Length::ShorterBy(k) => {
                // A parent cut from both sides ends k - skip elements
                // before the end of the original input.
                let tail = k.checked_sub(self.skip(None)?).filter(|&v| v >= 0)?;
                tail.checked_add(n).map(Start::Back)
            }
            _ => None,
        }
    }

    fn compose(self, relative: Self) -> Self {
        let start = relative.start.and_then(|child| self.nested_start(child));
        let length = match relative.length {
            Some(Length::ShorterBy(n)) => self.length.and_then(|m| m.shorten(n)),
            other => other,
        };
        // The child may use only part of the parent, but producing the
        // parent must still have succeeded. Translate its child's minimum
        // back into the original input's coordinate system.
        let minimum = self.minimum.zip(relative.minimum).map(|(parent, child)| {
            let removed = match self.length {
                Some(Length::ShorterBy(n)) => n,
                _ => self.skip(None).unwrap_or(0),
            };
            parent.max(removed.saturating_add(child))
        });
        Self {
            start,
            length,
            minimum,
            interval: None,
        }
    }

    fn common(self, other: Self) -> Self {
        Self {
            start: self.start.filter(|_| self.start == other.start),
            length: self.length.filter(|_| self.length == other.length),
            // A call is impossible only when every exit requires more input.
            minimum: self.minimum.zip(other.minimum).map(|(a, b)| a.min(b)),
            interval: self.interval.filter(|_| self.interval == other.interval),
        }
    }
}

pub(crate) type Results = HashMap<String, ViewBounds>;

fn result(f: &Function, known: &Results) -> ViewBounds {
    // Reference bindings are single-assignment. Multiple exits can agree
    // on the length without agreeing on the offset into the allocation.
    let mut slots = vec![ViewBounds::default(); f.locals.len()];
    for slot in &mut slots[..f.params] {
        *slot = ViewBounds::FULL;
    }
    let mut views: HashMap<Temp, ViewBounds> = HashMap::new();
    // Only an unmodified value parameter can stand for the caller's
    // original argument. Include indirect writes and loop back edges.
    let mut stable: Vec<_> = f.locals[..f.params]
        .iter()
        .map(|p| p.ty.is_integer() && p.mode == Mode::Value)
        .collect();
    for inst in &f.code {
        for (place, write) in accesses(f, &inst.op) {
            if write && place.slot < f.params {
                stable[place.slot] = false;
            }
        }
    }
    let mut parameters = HashMap::new();
    let mut lengths = HashMap::new();
    let mut answer: Option<ViewBounds> = None;
    for inst in &f.code {
        match &inst.op {
            Action::Load(t, p) if stable.get(p.slot) == Some(&true) => {
                parameters.insert(*t, p.slot);
            }
            Action::ZeroExtend(t, Operand::Temp(arg)) => {
                if let Some(&slot) = parameters.get(arg) {
                    parameters.insert(*t, slot);
                }
            }
            Action::Length(t, s, false) => {
                lengths.insert(*t, (*s, 0_i64));
            }
            Action::Compute(t, Op::Sub, Operand::Temp(base), Operand::Literal(n), Ty::Int)
                if *n >= 0 =>
            {
                if let Some(&(s, old)) = lengths.get(base) {
                    if let Some(amount) = old.checked_add(*n) {
                        lengths.insert(*t, (s, amount));
                    }
                }
            }
            Action::Slice(t, s, (lo, _), (hi, _)) => {
                let endpoint = |operand| match operand {
                    Operand::Literal(n) if n >= 0 => Some(Start::Front(n)),
                    Operand::Temp(t) => lengths
                        .get(&t)
                        .filter(|(slot, _)| slot == s)
                        .map(|&(_, n)| Start::Back(n)),
                    _ => None,
                };
                let start = endpoint(*lo);
                let end = endpoint(*hi);
                let length = match (start, end) {
                    (Some(Start::Front(a)), Some(Start::Front(b))) if a <= b => {
                        Some(Length::Fixed(b - a))
                    }
                    (Some(Start::Back(a)), Some(Start::Back(b))) if a >= b => {
                        Some(Length::Fixed(a - b))
                    }
                    (Some(Start::Front(a)), Some(Start::Back(b))) => {
                        a.checked_add(b).map(Length::ShorterBy)
                    }
                    _ => None,
                };
                let mut slice = ViewBounds {
                    start,
                    length,
                    minimum: None,
                    interval: None,
                };
                // A fixed upper index and an upper index measured from
                // the end both impose a minimum, even with a dynamic low.
                let upper = match end {
                    Some(Start::Front(n) | Start::Back(n)) => n,
                    None => 0,
                };
                slice.minimum = Some(slice.required().max(upper));
                let mut view = slots[*s].compose(slice);
                if slots[*s] == ViewBounds::FULL
                    && f.locals[*s].mode == Mode::Shared
                    && (start.is_none() || end.is_none())
                {
                    let high = (end != Some(Start::Back(0))).then_some(*hi);
                    view.interval = Interval::capture(*lo, high, &parameters);
                }
                views.insert(*t, view);
            }
            Action::Call(out, name, args) => {
                let [(t, Ty::View(_))] = out.as_slice() else {continue};
                let source = args
                    .iter()
                    .find_map(|arg| match arg {
                        Argument::Borrow(p, ..) => Some(slots[p.slot]),
                        _ => None,
                    })
                    .unwrap_or_default();
                let returned = known.get(name).copied().unwrap_or_default();
                let mut view = source.compose(returned);
                if source == ViewBounds::FULL {
                    if let Some(range) = returned.interval(args, inst.at) {
                        view.interval =
                            Interval::capture(range.low.0, range.high.map(|v| v.0), &parameters);
                    }
                }
                views.insert(*t, view);
            }
            Action::Bind(dst, src, result) => {
                slots[*dst] = match result {
                    Some(t) => views.get(t).copied().unwrap_or_default(),
                    None => slots[src.slot],
                };
            }
            Action::ReturnView(s) => {
                answer = Some(answer.map_or(slots[*s], |old| old.common(slots[*s])));
            }
            _ => {}
        }
    }
    answer.unwrap_or_default()
}

// Start with unknown results. Revisit only the callers of a function that
// gained information. Pure cycles without a known bound stay unknown.
pub(crate) fn collect(fs: &[Function], known: &mut Results) {
    known.insert("bytes.Buffer.Bytes".into(), ViewBounds::FULL);
    known.insert("bufio.Scanner.Bytes".into(), ViewBounds::FULL);
    let mut callers: HashMap<&str, Vec<&Function>> = HashMap::new();
    let mut pending = Vec::new();
    for f in fs {
        if !matches!(f.ret.as_slice(), [Ty::View(_)]) {
            continue;
        }
        pending.push(f);
        for inst in &f.code {
            if let Action::Call(out, name, _) = &inst.op {
                if matches!(out.as_slice(), [(_, Ty::View(_))]) {
                    callers.entry(name).or_default().push(f);
                }
            }
        }
    }
    while let Some(f) = pending.pop() {
        let value = result(f, known);
        if known.get(&f.name).copied().unwrap_or_default() != value {
            known.insert(f.name.clone(), value);
            if let Some(users) = callers.get(f.name.as_str()) {
                pending.extend(users.iter().copied());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_discards_unrepresentable_offsets() {
        let large = ViewBounds {
            start: Some(Start::Front(i64::MAX)),
            length: Some(Length::ShorterBy(i64::MAX)),
            minimum: None,
            interval: None,
        };
        assert_eq!(large.compose(large), ViewBounds::default());
        let suffix = ViewBounds {
            start: Some(Start::Back(1)),
            length: Some(Length::Fixed(1)),
            minimum: None,
            interval: None,
        };
        let prefix = ViewBounds {
            start: Some(Start::Front(0)),
            ..large
        };
        let nested = prefix.compose(suffix);
        assert_eq!(nested.start, None);
        assert_eq!(nested.length, suffix.length);
    }
}
