//! Loans of owned storage are live on paths to a use, up to their definition.
mod moves;
use crate::mir::*;
use crate::{Mode, Result};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Loan {
    owner: Place,
    unique: bool,
    start: usize,
}

fn accesses(f: &Function, op: &Action) -> Vec<(Place, bool)> {
    match op {
        Action::Bind(dst, src) => vec![(*src, f.locals[*dst].mode == Mode::Unique)],
        Action::Move(_, s) => vec![(Place::local(*s), true)],
        Action::Length(_, s, _) => vec![(Place::local(*s), false)],
        Action::Load(_, s) => vec![(*s, false)],
        Action::Store(s, _) => vec![(*s, true)],
        Action::Call(_, _, args) => args
            .iter()
            .filter_map(|a| match a {
                Argument::Borrow(place, write) => Some((*place, *write)),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

fn overlaps(a: Place, b: Place) -> bool {
    a.slot == b.slot
        && !matches!((a.index,b.index),
        (Some(Operand::Literal(i)),Some(Operand::Literal(j))) if i!=j)
}

// A value is a reachable use instruction, retained for diagnostics. The greatest
// such index makes the result deterministic even when a loop has no last trip.
type Uses = BTreeMap<Slot, usize>;
fn liveness(f: &Function, access: &[Vec<(Place, bool)>], loans: &[Option<Loan>]) -> Vec<Uses> {
    let mut live = vec![Uses::new(); f.code.len()];
    if loans.iter().all(Option::is_none) {
        return live;
    }
    let next = f.successors();
    loop {
        let mut changed = false;
        for (i, inst) in f.code.iter().enumerate().rev() {
            let mut uses = Uses::new();
            for &j in &next[i] {
                for (&r, &u) in &live[j] {
                    let last = uses.entry(r).or_default();
                    *last = (*last).max(u);
                }
            }
            if let Action::Bind(r, _) = inst.op {
                uses.remove(&r);
            }
            for (p, _) in &access[i] {
                if loans[p.slot].is_some() {
                    let last = uses.entry(p.slot).or_default();
                    *last = (*last).max(i);
                }
            }
            if live[i] != uses {
                live[i] = uses;
                changed = true;
            }
        }
        if !changed {
            return live;
        }
    }
}

pub(crate) fn check(f: &Function) -> Result<()> {
    let mut loans = vec![None; f.locals.len()];
    let mut access = Vec::new();
    for inst in &f.code {
        access.push(accesses(f, &inst.op));
        if let Action::Bind(dst, owner) = inst.op {
            loans[dst] = Some(Loan {
                owner,
                unique: f.locals[dst].mode == Mode::Unique,
                start: inst.at.line,
            });
        }
    }
    moves::check(f, &access)?;
    let live = liveness(f, &access, &loans);
    for (i, inst) in f.code.iter().enumerate() {
        let mut pending = Vec::new();
        for &(p, write) in &access[i] {
            let owner = if let Some(l) = loans[p.slot] {
                Place {
                    slot: l.owner.slot,
                    index: p.index.or(l.owner.index),
                }
            } else {
                p
            };
            let name = &f.locals[owner.slot].name;
            for (&r, &last) in &live[i] {
                let loan = loans[r].unwrap();
                if r != p.slot && (write || loan.unique) && overlaps(loan.owner, owner) {
                    let last_line = f.code[last].at.line;
                    return Err(inst.at.error("E201",format!(
                        "conflicting access to '{name}': '{}' borrowed it at line {}, last used at line {last_line}",
                        f.locals[r].name,loan.start
                    )));
                }
            }
            if pending
                .iter()
                .any(|&(root, unique)| overlaps(root, owner) && (unique || write))
            {
                return Err(inst.at.error(
                    "E201",
                    format!("overlapping arguments borrow '{name}' in the same call"),
                ));
            }
            pending.push((owner, write));
        }
    }
    Ok(())
}
