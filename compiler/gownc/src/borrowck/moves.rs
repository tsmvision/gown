//! A value is unavailable if any reachable path moved it without reinitializing it.
use super::*;
use std::collections::{BTreeSet, VecDeque};

pub(super) fn check(f: &Function, access: &[Vec<(Place, bool)>]) -> Result<()> {
    if !f.code.iter().any(|i| matches!(i.op, Action::Move(..))) {
        return Ok(());
    }
    let next = f.successors();
    let mut moved = vec![BTreeSet::new(); f.code.len()];
    let mut seen = vec![false; f.code.len()];
    let mut queue = VecDeque::from([0]);
    while let Some(i) = queue.pop_front() {
        let mut out = moved[i].clone();
        match f.code[i].op {
            Action::Move(_, s) => {
                out.insert(s);
            }
            Action::Zero(s)
            | Action::Store(
                Place {
                    slot: s,
                    index: None,
                },
                _,
            ) => {
                out.remove(&s);
            }
            _ => {}
        }
        for &j in &next[i] {
            let count = moved[j].len();
            moved[j].extend(&out);
            if !seen[j] || moved[j].len() != count {
                seen[j] = true;
                queue.push_back(j);
            }
        }
    }
    for (i, inst) in f.code.iter().enumerate() {
        if matches!(inst.op, Action::Store(Place { index: None, .. }, _)) {
            continue;
        }
        for (p, _) in &access[i] {
            if moved[i].contains(&p.slot) {
                return Err(inst.at.error(
                    "E204",
                    format!(
                        "use of moved buffer '{}', reinitialize it before use",
                        f.locals[p.slot].name
                    ),
                ));
            }
        }
    }
    Ok(())
}
