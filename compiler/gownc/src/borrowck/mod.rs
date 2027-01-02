//! Loans of owned storage are live on paths to a use, up to their definition.
mod initialized;
mod interval;
mod limits;
mod moves;
mod search;
mod view_bounds;
use crate::mir::*;
use crate::{Mode, Result, Span};
use std::collections::BTreeMap;
pub(crate) use view_bounds::collect as collect_subranges;
use view_bounds::ViewBounds;

#[derive(Clone, Copy)]
struct Loan<'a> {
    owner: Place,
    // A tee or multi-stream adapter keeps all later endpoints live too.
    additional: &'a [Place],
    unique: bool,
    // A cursor or CSV configuration lives in its own slot. Projections
    // address that storage while its loan still protects the endpoint.
    separate_storage: bool,
    bounds: Option<ViewBounds>,
    start: Span,
}

impl<'a> Loan<'a> {
    fn endpoints(self) -> impl Iterator<Item = Place> + 'a {
        std::iter::once(self.owner).chain(self.additional.iter().copied())
    }
}

fn accesses(f: &Function, op: &Action) -> Vec<(Place, bool)> {
    match op {
        Action::ReturnView(s) => vec![(Place::local(*s), false)],
        Action::StreamBorrow(dst, streams, _) => streams
            .iter()
            .map(|&p| (p, !f.locals[*dst].ty.is_cursor()))
            .collect(),
        Action::ReserveClose(s) => vec![(Place::local(*s), false)],
        Action::Bind(dst, src, _)
        | Action::Interface(dst, src, _)
        | Action::MapBind(dst, src, _) => {
            vec![(*src, f.locals[*dst].mode == Mode::Unique)]
        }
        Action::Move(_, s) => vec![(Place::local(*s), true)],
        Action::CloneOwners(_, s) => vec![(Place::local(*s), false)],
        Action::TakeOwner(_, p) if matches!(f.locals[p.slot].ty, crate::Ty::Owners(_, None)) => {
            vec![(Place::local(p.slot), true)]
        }
        Action::TakeOwner(_, p) => vec![(*p, true)],
        Action::PrintString(p) => vec![(*p, false)],
        Action::Length(_, s, _) | Action::Slice(_, s, ..) | Action::MapIter(_, s, ..) => {
            vec![(Place::local(*s), false)]
        }
        Action::MapSet(s, key, _)
        | Action::MapTake(_, _, s, key)
        | Action::MapLookup(_, _, s, key) => {
            let mut a = vec![(Place::local(*s), !matches!(op, Action::MapLookup(..)))];
            if let MapKey::Read(p) = key {
                a.push((*p, false));
            }
            a
        }
        Action::Load(_, s) | Action::RangeLoad(_, s) => vec![(*s, false)],
        Action::Store(s, _) => vec![(*s, true)],
        Action::Call(_, _, args) | Action::Invoke(_, _, args) | Action::Detached(_, args) => args
            .iter()
            .filter_map(|a| match a {
                Argument::Borrow(place, write, _) => Some((*place, *write)),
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
    // A reborrow can retain an adapter or several independent loans. Compute
    // their origins once per local, before the control-flow fixed point.
    let mut retained = vec![Vec::new(); loans.len()];
    if loans
        .iter()
        .flatten()
        .any(|loan| loan.separate_storage || !loan.additional.is_empty())
    {
        let mut stack = Vec::new();
        let mut visited = vec![usize::MAX; loans.len()];
        for (slot, origins) in retained.iter_mut().enumerate() {
            stack.push(slot);
            while let Some(parent) = stack.pop() {
                if visited[parent] == slot {
                    continue;
                }
                visited[parent] = slot;
                if let Some(loan) = loans[parent] {
                    if loan.separate_storage || !loan.additional.is_empty() {
                        origins.push(parent);
                    }
                    stack.extend(loan.endpoints().map(|p| p.slot));
                }
            }
        }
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
            if let Action::Bind(r, _, _)
            | Action::MapBind(r, _, _)
            | Action::Interface(r, _, _)
            | Action::StreamBorrow(r, ..) = inst.op
            {
                uses.remove(&r);
            }
            for (p, _) in &access[i] {
                if loans[p.slot].is_some() {
                    let last = uses.entry(p.slot).or_default();
                    *last = (*last).max(i);
                    for &origin in &retained[p.slot] {
                        let last = uses.entry(origin).or_default();
                        *last = (*last).max(i);
                    }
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

// Each shared result can reborrow another reference. Resolve every step
// back to owned storage while preserving the element of a projected access.
fn root(mut p: Place, loans: &[Option<Loan>]) -> Place {
    while let Some(loan) = loans[p.slot] {
        if loan.separate_storage {
            break;
        }
        p = Place {
            slot: loan.owner.slot,
            // Drop an index relative to a subrange, but keep the field
            // or fixed element that holds its source. A slice of a bare
            // buffer still overlaps that whole buffer.
            index: if loan.bounds.is_some() {
                loan.owner.index
            } else {
                loan.owner.index.or(p.index)
            },
        };
    }
    p
}
fn through(mut s: Slot, ancestor: Slot, loans: &[Option<Loan>]) -> bool {
    while s != ancestor {
        let Some(l) = loans[s] else { return false };
        s = l.owner.slot;
    }
    true
}
// A detached task has no join proving that a local borrow remains valid.
// Look through aliases, call results and interface adapters to find the
// original owner. Static literals and values are independent of this frame.
fn detached(
    f: &Function,
    loans: &[Option<Loan>],
    at: Span,
    name: &str,
    args: &[Argument],
) -> crate::Diagnostic {
    for arg in args {
        if let Argument::Forward(slot, use_at) = arg {
            let local = &f.locals[*slot];
            return at
                .error(
                    "E207",
                    format!("detached call could outlive callback '{}'", local.name),
                )
                .note(local.at, "the callback is valid only during this call")
                .note(*use_at, "this use would cross the task boundary")
                .help("remove 'go' and finish the callback before returning");
        }
        let Argument::Borrow(place, _, use_at) = arg else {continue};
        let origin = root(*place, loans);
        let local = &f.locals[origin.slot];
        let subject = match local.ty {
            crate::Ty::Writer => format!("request-scoped response writer '{}'", local.name),
            crate::Ty::Request => format!("HTTP request '{}'", local.name),
            _ if local.name.is_empty() => "a temporary value".into(),
            _ => format!("borrowed value '{}'", local.name),
        };
        let source = if origin.slot < f.params && local.mode != Mode::Value {
            "this parameter is borrowed only for the current call"
        } else {
            "this storage belongs to the current function"
        };
        let mut diag = at
            .error(
                "E207",
                format!("detached call to '{name}' could outlive {subject}"),
            )
            .note(local.at, source);
        if let Some(loan) = loans[place.slot] {
            diag = diag.note(loan.start, "the argument borrows from that storage here");
        }
        return diag
            .note(*use_at, "this borrow would cross the task boundary")
            .help("remove 'go' and finish the call before returning");
    }
    at.error(
        "E303",
        "go requires a named Gown worker with transferable values in the std profile",
    )
    .help("use a synchronous call")
}

// A scanner cannot move. Walk the incoming paths from each configuration
// site until the local is initialized. This includes loop back edges and
// allows independent scanners, fresh loop locals and disjoint branches.
fn check_scanner_setup(f: &Function) -> Result<()> {
    let mut predecessors = None;
    for (site, inst) in f.code.iter().enumerate() {
        let Action::Call(_, name, args) = &inst.op else { continue };
        if !matches!(
            name.as_str(),
            "bufio.Scanner.Split" | "bufio.Scanner.Buffer"
        ) {
            continue;
        }
        let Some(Argument::Borrow(receiver, _, _)) = args.first() else { continue };
        let incoming = predecessors.get_or_insert_with(|| {
            let mut prev = vec![Vec::new(); f.code.len()];
            for (i, edges) in f.successors().iter().enumerate() {
                for &j in edges {
                    prev[j].push(i);
                }
            }
            prev
        });
        let mut seen = vec![false; f.code.len()];
        let mut stack = incoming[site].clone();
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let prior = &f.code[i];
            match &prior.op {
                Action::StreamBorrow(slot, ..) if *slot == receiver.slot => continue,
                Action::Call(_, method, params)
                    if method == "bufio.Scanner.Scan"
                        && matches!(params.first(), Some(Argument::Borrow(p, _, _)) if p.slot == receiver.slot) =>
                {
                    return Err(inst
                        .at
                        .error(
                            "E205",
                            "cannot change scanner configuration after scanning has started",
                        )
                        .note(prior.at, "Scan can run before this call")
                        .help("call Buffer and Split before the first Scan"));
                }
                _ => stack.extend_from_slice(&incoming[i]),
            }
        }
    }
    Ok(())
}

pub(crate) fn check(f: &Function, results: &view_bounds::Results) -> Result<()> {
    check_scanner_setup(f)?;
    let mut loans = vec![None; f.locals.len()];
    let mut access = Vec::new();
    let mut subranges = BTreeMap::new();
    for inst in &f.code {
        match &inst.op {
            Action::Slice(t, ..) => {
                subranges.insert(*t, ViewBounds::default());
            }
            Action::Call(out, name, _) => {
                if let [(t, crate::Ty::View(_)), _, ..] = out.as_slice() {
                    // The other results describe status, not the extent of this view.
                    subranges.insert(*t, ViewBounds::default());
                } else if let [(t, crate::Ty::View(_))] = out.as_slice() {
                    let bounds = results.get(name).copied().unwrap_or_default();
                    if bounds != ViewBounds::FULL {
                        subranges.insert(*t, bounds);
                    }
                }
            }
            _ => {}
        }

        access.push(accesses(f, &inst.op));
        if let Action::StreamBorrow(dst, streams, _) = &inst.op {
            if let Some((&owner, additional)) = streams.split_first() {
                let cursor = f.locals[*dst].ty.is_cursor();
                loans[*dst] = Some(Loan {
                    owner,
                    additional,
                    separate_storage: cursor
                        || matches!(
                            f.locals[*dst].ty,
                            crate::Ty::CsvReader
                                | crate::Ty::CsvWriter
                                | crate::Ty::TabWriter
                                | crate::Ty::TarReader
                                | crate::Ty::TarWriter
                                | crate::Ty::ZipWriter
                                | crate::Ty::LzwReader
                                | crate::Ty::Bzip2Reader
                                | crate::Ty::FlateReader(_)
                                | crate::Ty::FlateWriter(_)
                                | crate::Ty::LzwWriter
                        ),
                    bounds: None,
                    unique: !cursor,
                    start: inst.at,
                });
            }
        } else if let Action::Bind(dst, owner, _)
        | Action::MapBind(dst, owner, _)
        | Action::Interface(dst, owner, _) = inst.op
        {
            loans[dst] = Some(Loan {
                owner,
                additional: &[],
                separate_storage: false,
                bounds: match inst.op {
                    Action::Bind(_, _, Some(t)) => subranges.get(&t).copied(),
                    // A slot loan overlaps the map, but its length and
                    // projections are independent of the map's key count.
                    Action::MapBind(..) => Some(ViewBounds::default()),
                    _ => None,
                },
                unique: f.locals[dst].mode == Mode::Unique,
                start: inst.at,
            });
        }
    }
    // Whole-owner moves and vacant elements are separate dataflow problems.
    // Report the first invalid access in MIR order regardless of which found it.
    if let Some((_, error)) = moves::first_error(f, &access)
        .into_iter()
        .chain(initialized::first_error(f, &access))
        .min_by_key(|(pc, _)| *pc)
    {
        return Err(error);
    }
    let live = liveness(f, &access, &loans);
    // Registrations occur only in the outer block and dominate all later
    // accesses. A mutable reference to an entire record permits replacement.
    let mut reserved = BTreeMap::new();
    for (i, inst) in f.code.iter().enumerate() {
        if let Action::Detached(name, args) = &inst.op {
            return Err(detached(f, &loans, inst.at, name, args));
        }
        if let Action::ReserveClose(slot) = inst.op {
            // A file borrow cannot replace the file. A record borrow can.
            if f.locals[slot].ty.record_id().is_some() {
                for (&r, &last) in &live[i] {
                    let loan = loans[r].unwrap();
                    if loan.unique
                        && loan.endpoints().any(|p| {
                            let owner = root(p, &loans);
                            owner.slot == slot && owner.index.is_none()
                        })
                    {
                        let name = &f.locals[slot].name;
                        return Err(inst.at.error("E206", format!(
                            "cannot reserve '{name}' while an exclusive borrow can replace it"
                        )).note(loan.start, "exclusive borrow starts here")
                          .note(f.code[last].at, "borrow is still needed here")
                          .help("finish the exclusive borrow first or borrow just the field you need"));
                    }
                }
            }
            reserved.insert(slot, inst.at);
            continue;
        }
        // A later registration runs first. Never permit its cleanup to
        // invalidate a borrowed argument of an earlier deferred call.
        if let Action::Release(p) = inst.op {
            if reserved.contains_key(&p.slot)
                || matches!(
                    f.locals[p.slot].ty,
                    crate::Ty::Scanner
                        | crate::Ty::BufferedReader
                        | crate::Ty::BufferedWriter
                        | crate::Ty::CsvReader
                        | crate::Ty::CsvWriter
                        | crate::Ty::TabWriter
                        | crate::Ty::TarReader
                        | crate::Ty::TarWriter
                        | crate::Ty::ZipWriter
                        | crate::Ty::LzwReader
                        | crate::Ty::Bzip2Reader
                        | crate::Ty::FlateReader(_)
                        | crate::Ty::FlateWriter(_)
                        | crate::Ty::LzwWriter
                )
            {
                for (&r, &last) in &live[i] {
                    let loan = loans[r].unwrap();
                    if through(r, p.slot, &loans)
                        || loan
                            .additional
                            .iter()
                            .any(|w| through(w.slot, p.slot, &loans))
                    {
                        let name = &f.locals[p.slot].name;
                        return Err(inst
                            .at
                            .error(
                                "E206",
                                format!("cleanup of '{name}' runs before a deferred borrow ends"),
                            )
                            .note(loan.start, "borrow registered here")
                            .note(f.code[last].at, "this call runs after cleanup")
                            .help("register cleanup first so that the borrower runs before it"));
                    }
                }
            }
        }
        let mut pending = Vec::new();
        let mut arguments = match &inst.op {
            Action::Call(_, _, args) | Action::Invoke(_, _, args) => args.as_slice(),
            _ => &[],
        }
        .iter()
        .filter_map(|a| match a {
            Argument::Borrow(_, _, at) => Some(*at),
            _ => None,
        });
        for &(p, write) in &access[i] {
            let owner = root(p, &loans);
            let at = arguments.next().unwrap_or(inst.at);

            let name = &f.locals[owner.slot].name;
            if write && owner.index.is_none() && f.locals[owner.slot].ty.record_id().is_some() {
                if let Some(&registration) = reserved.get(&owner.slot) {
                    return Err(at
                        .error(
                            "E206",
                            format!(
                                "exclusive access could replace '{name}' before deferred cleanup"
                            ),
                        )
                        .note(registration, "cleanup registered here")
                        .help("borrow a field or use a shared receiver for the whole record"));
                }
            }
            for (&r, &last) in &live[i] {
                let loan = loans[r].unwrap();
                if (write || loan.unique)
                    && !through(p.slot, r, &loans)
                    && loan
                        .endpoints()
                        .any(|target| overlaps(root(target, &loans), owner))
                {
                    let end = f.code[last].at;
                    let kind = if loan.unique { "exclusive" } else { "shared" };
                    let binding = &f.locals[r].name;
                    let by = if binding.is_empty() {
                        String::new()
                    } else {
                        format!(" by '{binding}'")
                    };
                    if matches!(&inst.op, Action::Call(_, method, _) if method == "bufio.Scanner.Scan")
                        && !loan.unique
                    {
                        let scanner = &f.locals[p.slot].name;
                        return Err(inst.at.error("E201", format!("'{scanner}.Scan()' would invalidate the current token borrowed{by}"))
                            .note(loan.start, "the current token is borrowed here")
                            .note(end, "this use still needs that token")
                            .help("finish using the bytes before scanning again or keep an owned copy with Text()"));
                    }
                    let action = match inst.op {
                        Action::Move(..) => "move",
                        Action::Store(..) | Action::MapSet(..) => "write to",
                        _ if write => "exclusively borrow",
                        _ => "read",
                    };
                    let article = if loan.unique { "an" } else { "a" };
                    return Err(inst.at.error("E201",format!(
                        "cannot {action} '{name}' during {article} {kind} borrow{by}, last used at line {}", end.line
                    )).note(loan.start, format!("{kind} borrow starts here"))
                      .note(end, if last < i { "borrow is used again on a loop iteration" } else { "borrow is still needed here" })
                      .help("finish using the borrow before accessing the owner, or use disjoint storage"));
                }
            }
            if let Some(&(_, _, first)) = pending
                .iter()
                .find(|&&(root, unique, _)| overlaps(root, owner) && (unique || write))
            {
                return Err(inst.at.error(
                    "E201",
                    format!("overlapping arguments borrow '{name}' in the same call"),
                ).note(first, "first borrow in this call")
                 .note(at, "this argument overlaps the first borrow")
                 .help("pass disjoint locations or copy the value before borrowing it for mutation"));
            }
            pending.push((owner, write, at));
        }
    }
    limits::check(f, &access, &loans, results)
}
