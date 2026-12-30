//! Express a view result relative to its one surviving borrowed input.
//! Unknown dimensions remain checked by the runtime.
use super::*;
use crate::Ty;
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ViewBounds {
    pub(super) skip: Option<i64>,
    pub(super) length: Option<Length>,
}

impl ViewBounds {
    pub(super) const FULL: Self = Self {
        skip: Some(0),
        length: Some(Length::ShorterBy(0)),
    };

    fn compose(self, relative: Self) -> Self {
        let skip = self
            .skip
            .zip(relative.skip)
            .and_then(|(a, b)| a.checked_add(b));
        let length = match relative.length {
            Some(Length::ShorterBy(n)) => self.length.and_then(|m| m.shorten(n)),
            other => other,
        };
        Self { skip, length }
    }

    fn common(self, other: Self) -> Self {
        Self {
            skip: self.skip.filter(|_| self.skip == other.skip),
            length: self.length.filter(|_| self.length == other.length),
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
    let mut lengths = HashMap::new();
    let mut answer: Option<ViewBounds> = None;
    for inst in &f.code {
        match &inst.op {
            Action::Length(t, s, false) => {
                lengths.insert(*t, *s);
            }
            Action::Slice(t, s, (lo, _), (hi, _)) => {
                let skip = match *lo {
                    Operand::Literal(n) if n >= 0 => Some(n),
                    _ => None,
                };
                let length = match *hi {
                    Operand::Literal(n) => skip.and_then(|start| Length::Fixed(n).shorten(start)),
                    Operand::Temp(t) if lengths.get(&t) == Some(s) => skip.map(Length::ShorterBy),
                    _ => None,
                };
                views.insert(*t, slots[*s].compose(ViewBounds { skip, length }));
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
                views.insert(*t, source.compose(returned));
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
