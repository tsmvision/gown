//! A value is unavailable if any reachable path moved it without reinitializing it.
use super::*;
use std::collections::{BTreeMap, VecDeque};

pub(super) fn first_error(
    f: &Function,
    access: &[Vec<(Place, bool)>],
) -> Option<(usize, crate::Diagnostic)> {
    if !f.code.iter().any(|i| matches!(i.op, Action::Move(..))) {
        return None;
    }
    let next = f.successors();
    // Keep one reachable move site per owner for the diagnostic, even at a join.
    let mut moved = vec![BTreeMap::new(); f.code.len()];
    let mut seen = vec![false; f.code.len()];
    let mut queue = VecDeque::from([0]);
    while let Some(i) = queue.pop_front() {
        let mut out = moved[i].clone();
        match f.code[i].op {
            Action::Move(_, s) => {
                out.insert(s, i);
            }
            Action::Vacant(s, ..)
            | Action::Zero(s)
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
            for (&slot, &site) in &out {
                moved[j].entry(slot).or_insert(site);
            }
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
            if let Some(&site) = moved[i].get(&p.slot) {
                let name = &f.locals[p.slot].name;
                let when = if site >= i {
                    " on a previous loop iteration"
                } else {
                    ""
                };
                // Explicit fallible cleanup moves the receiver into
                // ReleaseFields, even if the call returned an error.
                if let Action::Move(value, _) = f.code[site].op {
                    if f.code
                        .iter()
                        .any(|i| matches!(i.op, Action::ReleaseFields(t, _) if t == value))
                    {
                        let issue = inst.at
                            .error("E204", format!("use of '{name}' after cleanup"))
                            .note(f.code[site].at, format!("cleanup consumes '{name}' here{when}, even on error"))
                            .help("handle the cleanup result without using the consumed owner, or initialize a new value");
                        return Some((i, issue));
                    }
                }
                let kind = match f.locals[p.slot].ty {
                    crate::Ty::Timer => "timer",
                    crate::Ty::Ticker => "ticker",
                    crate::Ty::File => "file",
                    crate::Ty::Conn => "TCP connection",
                    crate::Ty::Listener => "TCP listener",
                    crate::Ty::Row => "row",
                    crate::Ty::Mux => "HTTP multiplexer",
                    crate::Ty::Map(_) => "map",
                    crate::Ty::OwnedRecord(..) => "struct",
                    crate::Ty::String => "string",
                    crate::Ty::Owners(..) => "collection",
                    _ => "buffer",
                };
                let issue = inst
                    .at
                    .error("E204", format!("use of moved {kind} '{name}'"))
                    .note(
                        f.code[site].at,
                        format!("ownership of '{name}' moves here{when}"),
                    )
                    .help(format!(
                        "borrow '{name}' for reading or reinitialize it on every path before use"
                    ));
                return Some((i, issue));
            }
        }
    }
    None
}
