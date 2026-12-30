//! Reject accesses proven invalid before emitting IR. The runtime still checks
//! every dynamic access, including cases where the compiler lacks a fact.
use super::*;
use crate::{Element, Op, Ty};
use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

// Matches the element count limit used by @buf.make and @buf.append.
const MAX_CAP: i64 = i64::MAX / 8;

// A zeroed array needs one default regardless of its length. Explicit
// overrides include unknown writes, which hide an earlier default zero.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Members {
    default: Option<i64>,
    values: BTreeMap<i64, Option<i64>>,
}

impl Members {
    fn get(&self, index: i64) -> Option<i64> {
        self.values.get(&index).copied().unwrap_or(self.default)
    }

    fn write(&mut self, index: i64, value: Option<i64>) {
        if value == self.default {
            self.values.remove(&index);
        } else {
            self.values.insert(index, value);
        }
    }

    fn intersection(&self, other: &Self) -> Self {
        let agree = |a, b| if a == b { a } else { None };
        let mut common = Self {
            default: agree(self.default, other.default),
            ..Self::default()
        };
        for &i in self.values.keys().chain(other.values.keys()) {
            common.write(i, agree(self.get(i), other.get(i)));
        }
        common
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Fact {
    Integer(i64),
    Aggregate(Rc<Members>),
    // An unknown length or capacity is still at least the length of that
    // same, unchanged buffer. Preserve the read site for diagnostics.
    End {
        owner: Slot,
        capacity: bool,
        at: Span,
    },
    // A clone has the current length of this slot, but owns its storage.
    // Keep a direct link to the source even for a chain of clones.
    SameLength(Slot),
    Buffer {
        len: Option<i64>,
        cap: Option<i64>,
    },
}

impl Fact {
    fn dependency(&self) -> Option<Slot> {
        match self {
            Self::End { owner, .. } | Self::SameLength(owner) => Some(*owner),
            _ => None,
        }
    }
}

type Locals = BTreeMap<Slot, Fact>;

#[derive(Default)]
struct State {
    locals: Locals,
    // Avoid scanning every fact on stores to unrelated slots.
    extent_sources: BTreeSet<Slot>,
    // MIR temporaries are defined and used within the same basic block.
    temps: BTreeMap<Temp, Fact>,
}

// Full views of a buffer share its bounds. Two strings in one record
// and a scanner's token and its reader can have unrelated lengths.
fn extent_owner(f: &Function, slot: Slot, loans: &[Option<Loan>]) -> Slot {
    let owner = root(Place::local(slot), loans);
    if owner.index.is_none()
        && matches!(
            f.locals[owner.slot].ty,
            Ty::Buffer(_) | Ty::String | Ty::ByteBuffer
        )
    {
        owner.slot
    } else {
        slot
    }
}

impl State {
    fn entry(locals: Locals) -> Self {
        let extent_sources = locals.values().filter_map(Fact::dependency).collect();
        Self {
            locals,
            extent_sources,
            ..Self::default()
        }
    }

    fn forget_extent(&mut self, slot: Slot) {
        if self.extent_sources.remove(&slot) {
            let depends = |fact: &Fact| fact.dependency() == Some(slot);
            self.locals.retain(|_, fact| !depends(fact));
            self.temps.retain(|_, fact| !depends(fact));
        }
    }

    fn number(&self, x: Operand) -> Option<i64> {
        match x {
            Operand::Nil => None,
            Operand::Literal(n) => Some(n),
            Operand::Temp(t) => match self.temps.get(&t) {
                Some(Fact::Integer(n)) => Some(*n),
                _ => None,
            },
        }
    }

    fn buffer(&self, s: Slot) -> (Option<i64>, Option<i64>) {
        match self.locals.get(&s) {
            Some(Fact::Buffer { len, cap }) => (*len, *cap),
            _ => (None, None),
        }
    }

    fn length_source(&self, s: Slot) -> Slot {
        match self.locals.get(&s) {
            Some(Fact::SameLength(owner)) => *owner,
            _ => s,
        }
    }

    fn load(&self, f: &Function, mut p: Place, loans: &[Option<Loan>]) -> Option<Fact> {
        // A scanner depends on its reader, but the token bytes are separate
        // storage. Follow only references to the same declared value.
        while let Some(loan) = loans[p.slot] {
            if f.ty(loan.owner) != f.locals[p.slot].ty {
                return None;
            }
            p = Place {
                slot: loan.owner.slot,
                index: loan.owner.index.or(p.index),
            };
        }
        let fact = self.locals.get(&p.slot)?;
        let Some(index) = p.index else { return Some(fact.clone()) };
        let Fact::Aggregate(members) = fact else { return None };
        if !f.ty(p).is_integer() {
            return None;
        }
        members.get(self.number(index)?).map(Fact::Integer)
    }

    fn write_member(&mut self, f: &Function, p: Place, index: Operand, value: Option<i64>) {
        if !matches!(
            f.locals[p.slot].ty,
            Ty::Array(..) | Ty::Record(..) | Ty::OwnedRecord(..)
        ) || !f.ty(p).is_integer()
        {
            return;
        }
        let Some(i) = self.number(index) else {
            // A dynamic write may select any element of this array.
            self.locals.remove(&p.slot);
            return;
        };
        let fact = self
            .locals
            .entry(p.slot)
            .or_insert_with(|| Fact::Aggregate(Rc::default()));
        if let Fact::Aggregate(members) = fact {
            Rc::make_mut(members).write(i, value);
        }
    }

    fn apply(&mut self, f: &Function, inst: &Instruction, loans: &[Option<Loan>]) {
        use Fact::{Buffer, Integer};
        let (t, fact) = match inst.op {
            Action::Bind(s, ..) => {
                // A loop can bind a fresh token or field to the same slot.
                self.forget_extent(s);
                return;
            }
            Action::Zero(s) => {
                self.forget_extent(s);
                let fact = match f.locals[s].ty {
                    Ty::Int | Ty::Uint32 | Ty::Bool => Integer(0),
                    Ty::Array(..) | Ty::Record(..) | Ty::OwnedRecord(..) => {
                        Fact::Aggregate(Rc::new(Members {
                            default: Some(0),
                            ..Members::default()
                        }))
                    }
                    Ty::Buffer(_) | Ty::ByteBuffer | Ty::StringIntMap | Ty::String => Buffer {
                        len: Some(0),
                        cap: Some(0),
                    },
                    _ => return,
                };
                self.locals.insert(s, fact);
                return;
            }
            Action::Load(t, p) => (t, self.load(f, p, loans)),
            Action::Store(p, x) => {
                let p = root(p, loans);
                if let Some(index) = p.index {
                    self.write_member(f, p, index, self.number(x));
                } else {
                    self.forget_extent(p.slot);
                    let fact = match x {
                        Operand::Nil => None,
                        Operand::Literal(n) => Some(Integer(n)),
                        Operand::Temp(t) => self.temps.get(&t).cloned(),
                    };
                    if let Some(fact) = fact {
                        self.locals.insert(p.slot, fact);
                    } else {
                        self.locals.remove(&p.slot);
                    }
                }
                return;
            }
            Action::OwnedText(t, ref text) => (
                t,
                Some(Buffer {
                    len: Some(text.len() as i64),
                    cap: None,
                }),
            ),
            Action::Move(t, s) => {
                self.forget_extent(s);
                (t, self.locals.remove(&s))
            }
            Action::MapSet(s, ..) => {
                self.locals.remove(&root(Place::local(s), loans).slot);
                return;
            }
            Action::Make(t, _, n, c) => (
                t,
                Some(Buffer {
                    len: self.number(n),
                    cap: self.number(c),
                }),
            ),
            Action::Append(t, _, Operand::Temp(src), _) => {
                let Some(&Buffer {len, cap}) = self.temps.get(&src) else { return };
                let cap = match (len, cap) {
                    (Some(n), Some(c)) if n == c => c.checked_mul(2).and_then(|x| x.checked_add(1)),
                    (Some(_), c) => c,
                    _ => None,
                };
                (
                    t,
                    Some(Buffer {
                        len: len.and_then(|n| n.checked_add(1)),
                        cap,
                    }),
                )
            }
            Action::Length(t, s, capacity) => {
                let owner = extent_owner(f, s, loans);
                let (len, cap) = self.buffer(owner);
                let fact = match if capacity { cap } else { len } {
                    Some(n) => Some(Integer(n)),
                    None if f.locals[s].ty == Ty::StringIntMap => None,
                    None => Some(Fact::End {
                        owner,
                        capacity,
                        at: inst.at,
                    }),
                };
                (t, fact)
            }
            Action::ZeroExtend(t, x) | Action::CheckedNarrow(t, x) => {
                (t, self.number(x).map(Integer))
            }
            Action::Compute(t, op, x, y, ty) => {
                let (Some(x),Some(y)) = (self.number(x),self.number(y)) else { return };
                let n = match op {
                    Op::Add => x.wrapping_add(y),
                    Op::Sub => x.wrapping_sub(y),
                    Op::Mul => x.wrapping_mul(y),
                    // A later loop iteration can invalidate the initial zero.
                    // Diagnose it only after the data flow has converged.
                    Op::Div | Op::Rem if y == 0 => return,
                    Op::Div => x.wrapping_div(y),
                    Op::Rem => x.wrapping_rem(y),
                    Op::Eq => i64::from(x == y),
                    Op::Ne => i64::from(x != y),
                    Op::Lt => i64::from(x < y),
                    Op::Le => i64::from(x <= y),
                    Op::Gt => i64::from(x > y),
                    Op::Ge => i64::from(x >= y),
                };
                (
                    t,
                    Some(Integer(if ty == Ty::Uint32 {
                        i64::from(n as u32)
                    } else {
                        n
                    })),
                )
            }
            // The bundled clones allocate independent storage. Only the
            // source length carries over, even if it has spare capacity.
            Action::Call(ref results, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "bytes.Clone" | "slices.Clone" | "strings.Clone"
                ) =>
            {
                let [(dst, ty)] = results.as_slice() else { return };
                let known = |len| Buffer {
                    len: Some(len),
                    cap: (*ty != Ty::String).then_some(len),
                };
                let fact = match args.as_slice() {
                    [Argument::StaticString(text)] => known(text.len() as i64),
                    [Argument::Borrow(p, false, _)] if p.index.is_none() => {
                        let owner = extent_owner(f, p.slot, loans);
                        match self.buffer(owner).0 {
                            Some(n) => known(n),
                            None => Fact::SameLength(self.length_source(owner)),
                        }
                    }
                    _ => return,
                };
                (*dst, Some(fact))
            }
            // These routines only reorder elements. They preserve both
            // numeric bounds and saved ends of dynamically sized buffers.
            Action::Call(_, ref name, _)
                if matches!(
                    name.as_str(),
                    "slices.Sort" | "slices.SortFunc" | "slices.Reverse"
                ) =>
            {
                return;
            }
            Action::Call(_, ref name, ref args) => {
                for arg in args {
                    let Argument::Borrow(p,true,_) = arg else { continue };
                    let p = root(*p, loans);
                    if let Some(index) = p.index {
                        self.write_member(f, p, index, None);
                        continue;
                    }
                    let s = p.slot;
                    let (len, cap) = self.buffer(s);
                    // A mutable call can invalidate every fact about the argument.
                    self.forget_extent(s);
                    self.locals.remove(&s);
                    match (name.as_str(), args.last()) {
                        ("bytes.Buffer.Reset", _) => {
                            self.locals.insert(s, Buffer { len: Some(0), cap });
                        }
                        ("bytes.Buffer.WriteString", Some(Argument::Text(text))) => {
                            let len = len.and_then(|n| n.checked_add(text.len() as i64));
                            self.locals.insert(s, Buffer { len, cap: None });
                        }
                        _ => {}
                    }
                }
                return;
            }
            _ => return,
        };
        if let Some(fact) = fact {
            if let Some(owner) = fact.dependency() {
                self.extent_sources.insert(owner);
            }
            self.temps.insert(t, fact);
        }
    }

    fn validate(
        &self,
        f: &Function,
        i: usize,
        access: &[(Place, bool)],
        loans: &[Option<Loan>],
    ) -> Result<()> {
        let inst = &f.code[i];
        let at = inst.at;
        let check_byte = |x| {
            if let Some(n) = self.number(x) {
                if !(0..=255).contains(&n) {
                    return Err(at
                        .error("E105", format!("byte value {n} is outside 0..=255"))
                        .help("use an integer buffer if the value needs more than one byte"));
                }
            }
            Ok(())
        };
        for &(p, _) in access {
            if let (Ty::Buffer(_) | Ty::String, Some(index)) = (f.locals[p.slot].ty, p.index) {
                let s = extent_owner(f, p.slot, loans);
                let (len, _) = self.buffer(s);
                check_index(at, self.number(index), len)?;
                if let Operand::Temp(t) = index {
                    if let Some(&Fact::End {
                        owner,
                        capacity,
                        at: read,
                    }) = self.temps.get(&t)
                    {
                        // Keep the read tied to its actual owner. A later
                        // replacement can break equality in either direction.
                        if self.length_source(owner) == self.length_source(s) {
                            let reason = if capacity {
                                "index equals capacity, which is at least the length"
                            } else {
                                "index equals the length"
                            };
                            let source = if capacity { "capacity" } else { "length" };
                            let note = if owner == s {
                                format!("{source} of this value read here")
                            } else {
                                format!("{source} read here from a value with the same length")
                            };
                            return Err(at
                                .error("E104", reason)
                                .note(read, note)
                                .help("use an index strictly less than the length"));
                        }
                    }
                }
            }
        }
        match inst.op {
            Action::Call(_, ref name, ref args) if name == "http.ResponseWriter.WriteHeader" => {
                if let Some(Argument::Value(code, Ty::Int)) = args.last() {
                    if let Some(n) = self.number(*code) {
                        if !(100..=599).contains(&n) {
                            return Err(
                                at.error("E105", format!("HTTP status {n} is outside 100..=599"))
                            );
                        }
                    }
                }
            }
            Action::Compute(_, op @ (Op::Div | Op::Rem), _, y, _) if self.number(y) == Some(0) => {
                return Err(op.zero_divisor(at));
            }
            Action::CheckedNarrow(_, x) => {
                if let Some(n) = self.number(x) {
                    if u32::try_from(n).is_err() {
                        return Err(at
                            .error(
                                "E105",
                                format!("cannot convert {n} to uint32, expected 0..=4294967295"),
                            )
                            .help("keep the signed integer or check its range before converting"));
                    }
                }
            }
            Action::Bounds(x, n) => check_index(at, self.number(x), Some(n as i64))?,
            Action::Make(_, _, x, y) => {
                let (len, cap) = (self.number(x), self.number(y));
                for (name, value) in [("length", len), ("capacity", cap)] {
                    if let Some(n) = value {
                        if !(0..=MAX_CAP).contains(&n) {
                            return Err(at.error(
                                "E105",
                                format!("buffer {name} {n} is outside 0..={MAX_CAP}"),
                            ));
                        }
                    }
                }
                if let (Some(n), Some(c)) = (len, cap) {
                    if n > c {
                        return Err(at
                            .error("E105", format!("buffer length {n} exceeds capacity {c}"))
                            .help("reduce the length or reserve at least that many elements"));
                    }
                }
            }
            Action::Store(p, x)
                if p.index.is_some() && f.locals[p.slot].ty == Ty::Buffer(Element::Byte) =>
            {
                check_byte(x)?
            }
            Action::Append(_, kind, Operand::Temp(src), x) => {
                if kind == Element::Byte {
                    check_byte(x)?;
                }
                if let Some(&Fact::Buffer {
                    len: Some(n),
                    cap: Some(c),
                }) = self.temps.get(&src)
                {
                    if n == c && c > MAX_CAP / 2 {
                        return Err(at.error(
                            "E105",
                            format!("growing capacity {c} would exceed {MAX_CAP} elements"),
                        ));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn check_index(at: Span, index: Option<i64>, len: Option<i64>) -> Result<()> {
    if len == Some(0) && index.is_none() {
        return Err(at
            .error("E104", "cannot index an empty array or buffer")
            .help("initialize at least one element before indexing"));
    }
    if let Some(i) = index {
        if i < 0 || matches!(len, Some(n) if i >= n) {
            let reason = match len {
                Some(n) => format!("index {i} is out of bounds for length {n}"),
                None => format!("index {i} is negative"),
            };
            return Err(at
                .error("E104", reason)
                .help("use an index at least zero and less than the length"));
        }
    }
    Ok(())
}

fn intersect(known: &mut Locals, incoming: &Locals) -> bool {
    let mut changed = false;
    known.retain(|s, fact| {
        let other = incoming.get(s);
        if other == Some(fact) {
            return true;
        }
        if let (
            Fact::End {
                owner: a,
                capacity: x,
                ..
            },
            Some(Fact::End {
                owner: b,
                capacity: y,
                ..
            }),
        ) = (&*fact, other)
        {
            // Either incoming read site is an example of the same bound.
            if a == b && x == y {
                return true;
            }
        }
        if let (Fact::Aggregate(a), Some(Fact::Aggregate(b))) = (&mut *fact, other) {
            let common = a.intersection(b);
            if **a != common {
                *a = Rc::new(common);
                changed = true;
            }
            return true;
        }
        if let (
            Fact::Buffer { len, cap },
            Some(Fact::Buffer {
                len: other_len,
                cap: other_cap,
            }),
        ) = (fact, other)
        {
            // Length and capacity can agree independently.
            if len.is_some() && len != other_len {
                *len = None;
                changed = true;
            }
            if cap.is_some() && cap != other_cap {
                *cap = None;
                changed = true;
            }
            return true;
        }
        changed = true;
        false
    });
    changed
}

pub(super) fn check(
    f: &Function,
    access: &[Vec<(Place, bool)>],
    loans: &[Option<Loan>],
) -> Result<()> {
    if f.code.is_empty() {
        return Ok(());
    }
    let next = f.successors();
    let falls_through = |i: usize| {
        !matches!(
            f.code[i].op,
            Action::Jump(_) | Action::Branch(..) | Action::Return(_) | Action::ReturnView(_)
        )
    };
    let mut entries = BTreeMap::from([(0, Locals::new())]);
    let mut pending = VecDeque::from([0]);
    // At a join keep only facts that all paths agree on. A loop can invalidate
    // the first trip's constants, so report errors only after convergence.
    while let Some(start) = pending.pop_front() {
        let mut state = State::entry(entries[&start].clone());
        let mut end = start;
        while falls_through(end) {
            state.apply(f, &f.code[end], loans);
            end += 1;
        }
        for &succ in &next[end] {
            if let Some(known) = entries.get_mut(&succ) {
                if !intersect(known, &state.locals) {
                    continue;
                }
            } else {
                entries.insert(succ, state.locals.clone());
            }
            pending.push_back(succ);
        }
    }

    let mut state = State::default();
    for (i, inst) in f.code.iter().enumerate() {
        if matches!(inst.op, Action::Label(_)) {
            state = State::entry(entries.remove(&i).unwrap_or_default());
        }
        state.validate(f, i, &access[i], loans)?;
        state.apply(f, inst, loans);
    }
    Ok(())
}
