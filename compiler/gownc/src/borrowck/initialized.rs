//! Fixed arrays can be initialized one slot at a time. A bit denotes a
//! possible hole. Control-flow joins keep holes from either predecessor.
use super::*;
use std::collections::VecDeque;
use std::rc::Rc;

type Holes = BTreeMap<Slot, Rc<Vec<u64>>>;

fn join(to: &mut Holes, from: &Holes) -> bool {
    let mut changed = false;
    for (&slot, bits) in from {
        if let Some(old) = to.get_mut(&slot) {
            if Rc::ptr_eq(old, bits) {
                continue;
            }
            if old.iter().zip(bits.iter()).any(|(&a, &b)| b & !a != 0) {
                changed = true;
                for (a, b) in Rc::make_mut(old).iter_mut().zip(bits.iter()) {
                    *a |= b;
                }
            }
        } else {
            to.insert(slot, bits.clone());
            changed = true;
        }
    }
    changed
}
fn change(state: &mut Holes, s: Slot, n: usize, i: usize, missing: bool) {
    if !missing && !state.contains_key(&s) {
        return;
    }
    let bits = state
        .entry(s)
        .or_insert_with(|| Rc::new(vec![0; (n + 63) / 64]));
    let mask = 1 << (i % 64);
    let word = &mut Rc::make_mut(bits)[i / 64];
    if missing {
        *word |= mask;
    } else {
        *word &= !mask;
    }
    if !missing && bits.iter().all(|&x| x == 0) {
        state.remove(&s);
    }
}

// Trace one reaching move only on a failing read. Keeping a source location
// per element at every instruction would discard the compact bitset advantage.
fn move_site(
    f: &Function,
    next: &[Vec<usize>],
    reachable: &[bool],
    read: usize,
    slot: Slot,
    index: usize,
) -> Option<usize> {
    let matches = |p: Place| {
        p.slot == slot && matches!(p.index, Some(Operand::Literal(n)) if n as usize == index)
    };
    let mut queue = VecDeque::new();
    for (pc, inst) in f.code.iter().enumerate() {
        if reachable[pc] && matches!(inst.op, Action::TakeOwner(_, p) if matches(p)) {
            for &dst in &next[pc] {
                queue.push_back((dst, pc));
            }
        }
    }
    let mut visited = vec![false; f.code.len()];
    while let Some((pc, origin)) = queue.pop_front() {
        if pc == read {
            return Some(origin);
        }
        if visited[pc] {
            continue;
        }
        visited[pc] = true;
        match f.code[pc].op {
            Action::Vacant(s, ..) if s == slot => continue,
            Action::Store(p, _) if (p.slot == slot && p.index.is_none()) || matches(p) => continue,
            Action::TakeOwner(_, p) if matches(p) => continue,
            _ => queue.extend(next[pc].iter().map(|&dst| (dst, origin))),
        }
    }
    None
}

pub(super) fn first_error(
    f: &Function,
    access: &[Vec<(Place, bool)>],
) -> Option<(usize, crate::Diagnostic)> {
    if !f
        .code
        .iter()
        .any(|i| matches!(i.op, Action::Vacant(..) | Action::TakeOwner(..)))
    {
        return None;
    }
    let next = f.successors();
    let mut before = vec![Holes::new(); f.code.len()];
    let mut seen = vec![false; f.code.len()];
    let mut queue = VecDeque::from([0]);
    seen[0] = true;
    while let Some(pc) = queue.pop_front() {
        let mut out = before[pc].clone();
        match f.code[pc].op {
            Action::Vacant(s, _, n) if n > 0 => {
                let mut bits = vec![u64::MAX; (n + 63) / 64];
                if n % 64 != 0 {
                    *bits.last_mut().unwrap() = (1 << (n % 64)) - 1;
                }
                out.insert(s, Rc::new(bits));
            }
            Action::Store(
                Place {
                    slot: s,
                    index: None,
                },
                _,
            ) => {
                out.remove(&s);
            }
            Action::Store(p, _) | Action::TakeOwner(_, p) => {
                if let (crate::Ty::Owners(_, Some(n)), Some(Operand::Literal(i))) =
                    (f.locals[p.slot].ty, p.index)
                {
                    change(
                        &mut out,
                        p.slot,
                        n,
                        i as usize,
                        matches!(f.code[pc].op, Action::TakeOwner(..)),
                    );
                }
            }
            _ => {}
        }
        for &dst in &next[pc] {
            if join(&mut before[dst], &out) || !seen[dst] {
                seen[dst] = true;
                queue.push_back(dst);
            }
        }
    }
    for (pc, inst) in f.code.iter().enumerate() {
        if matches!(inst.op, Action::Store(..) | Action::Length(..)) {
            continue;
        }
        for (place, _) in &access[pc] {
            let Some(bits)=before[pc].get(&place.slot) else {continue};
            let i = if let Some(Operand::Literal(i)) = place.index {
                let i = i as usize;
                if bits[i / 64] & (1 << (i % 64)) == 0 {
                    continue;
                }
                i
            } else {
                let (word, mask) = bits.iter().enumerate().find(|(_, x)| **x != 0).unwrap();
                word * 64 + mask.trailing_zeros() as usize
            };
            let local = &f.locals[place.slot];
            let mut issue = inst.at.error(
                "E209",
                format!(
                    "element '{}[{i}]' may be uninitialized or moved",
                    local.name
                ),
            );
            if let Some(site) = move_site(f, &next, &seen, pc, place.slot, i) {
                let when = if site >= pc {
                    " on a previous loop iteration"
                } else {
                    ""
                };
                issue = issue.note(
                    f.code[site].at,
                    format!("ownership of '{}[{i}]' moves here{when}", local.name),
                );
            }
            issue = issue
                .note(local.at, "fixed owner array declared here")
                .help("initialize this element on every path before reading or borrowing it");
            return Some((pc, issue));
        }
    }
    None
}
