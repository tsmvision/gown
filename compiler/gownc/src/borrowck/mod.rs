//! Last-use analysis for a single basic block. References only point at integer slots.
use crate::mir::*;
use crate::{Result, Ty};
struct Loan {
    owner: Slot,
    reference: Slot,
    unique: bool,
    start: usize,
}

fn accesses(f: &Function, op: &Action) -> Vec<(Slot, bool)> {
    match op {
        Action::Bind(dst, src) => vec![(*src, f.locals[*dst].ty == Ty::Unique)],
        Action::Load(_, s) => vec![(*s, false)],
        Action::Store(s, _) => vec![(*s, true)],
        Action::Call(_, _, args) => args
            .iter()
            .filter_map(|a| match a {
                Argument::Borrow(slot, write) => Some((*slot, *write)),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

pub(crate) fn check(f: &Function) -> Result<()> {
    let mut last = vec![0; f.locals.len()];
    for (i, inst) in f.code.iter().enumerate() {
        for (s, _) in accesses(f, &inst.op) {
            last[s] = i;
        }
    }
    let mut roots: Vec<Slot> = (0..f.locals.len()).collect();
    let mut loans: Vec<Loan> = Vec::new();
    for (i, inst) in f.code.iter().enumerate() {
        loans.retain(|l| last[l.reference] >= i);
        let mut pending: Vec<(Slot, bool)> = vec![];
        for (slot, write) in accesses(f, &inst.op) {
            let owner = roots[slot];
            let name = &f.locals[owner].name;
            for loan in &loans {
                if loan.owner == owner && loan.reference != slot && (write || loan.unique) {
                    let last_line = f.code[last[loan.reference]].at.line;
                    return Err(inst.at.error("E201",format!(
                        "conflicting access to '{name}': '{}' borrowed it at line {}, last used at line {last_line}",
                        f.locals[loan.reference].name,loan.start
                    )));
                }
            }
            if pending
                .iter()
                .any(|(root, unique)| *root == owner && (*unique || write))
            {
                return Err(inst.at.error(
                    "E201",
                    format!("overlapping arguments borrow '{name}' in the same call"),
                ));
            }
            pending.push((owner, write));
        }
        if let Action::Bind(dst, src) = inst.op {
            roots[dst] = src;
            loans.push(Loan {
                owner: src,
                reference: dst,
                unique: f.locals[dst].ty == Ty::Unique,
                start: inst.at.line,
            });
        }
    }
    Ok(())
}
