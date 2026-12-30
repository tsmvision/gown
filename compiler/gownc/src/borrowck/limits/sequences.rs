//! Propagate bundled byte and string operation results into the bounds analysis.
use super::*;

impl State {
    fn known_bytes<'a>(
        &'a self,
        input: &'a Argument,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<search::Input<'a>> {
        use search::Input::*;
        match input {
            Argument::StaticString(value) => Some(Bytes(value.as_bytes())),
            Argument::Borrow(p, false, _) if p.index.is_none() => {
                let slot = extent_owner(f, p.slot, loans);
                let Fact::Buffer { contents, len, .. } = self.locals.get(&slot)? else { return None };
                if *len == Some(0) {
                    return Some(Bytes(&[]));
                }
                match contents.as_ref()? {
                    Contents::Zeroes => Some(Zeroes(len.filter(|n| (0..=MAX_CAP).contains(n)))),
                    Contents::Literal(data) => {
                        let end = data.offset.checked_add(usize::try_from((*len)?).ok()?)?;
                        data.bytes.get(data.offset..end).map(Bytes)
                    }
                }
            }
            _ => None,
        }
    }

    // Copy writes a prefix without changing either descriptor. Use the
    // same proof for the count and for removal of the old contents.
    pub(super) fn copy_elements(
        &mut self,
        dst: Slot,
        source: &Argument,
        at: Span,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<Fact> {
        let count = match source {
            Argument::StaticString(text) => {
                let n = text.len() as i64;
                let (len, cap) = self.buffer(dst);
                match len {
                    Some(d) => Some(Fact::Integer(d.min(n))),
                    None if n == 0 => Some(Fact::Integer(0)),
                    None if matches!(cap, Some(c) if c <= n) => {
                        Some(self.bound_fact(dst, false, at))
                    }
                    None => None,
                }
            }
            Argument::Borrow(p, false, _) if p.index.is_none() => {
                let src = extent_owner(f, p.slot, loans);
                self.copy_count(dst, src, at)
            }
            // A string field has its own extent within the record.
            Argument::Borrow(..) => (self.buffer(dst).0 == Some(0)).then_some(Fact::Integer(0)),
            _ => unreachable!(),
        };

        let full = match &count {
            Some(Fact::Integer(0)) => return count,
            Some(Fact::Integer(n)) => Some(*n) == self.buffer(dst).0,
            Some(Fact::End { owner, .. }) => *owner == dst,
            _ => false,
        };
        let copied = match source {
            Argument::StaticString(text) if full => Some(Contents::Literal(Rc::new(KnownBytes {
                bytes: Rc::from(text.as_bytes()),
                is_text: false,
                offset: 0,
                at,
            }))),
            Argument::Borrow(p, false, _) if p.index.is_none() => {
                let src = extent_owner(f, p.slot, loans);
                match self.contents(src) {
                    // Even an unknown prefix leaves an all-zero destination unchanged.
                    Some(Contents::Zeroes)
                        if matches!(self.contents(dst), Some(Contents::Zeroes)) =>
                    {
                        return count
                    }
                    // A byte destination may end inside a UTF-8 code point.
                    Some(Contents::Literal(data)) if full && data.is_text => {
                        Some(Contents::Literal(Rc::new(KnownBytes {
                            is_text: false,
                            ..(**data).clone()
                        })))
                    }
                    known if full => known.cloned(),
                    _ => None,
                }
            }
            _ => None,
        };
        self.forget_contents(dst, loans);
        if let Some(value) = copied {
            let mut current = dst;
            loop {
                let fact = self
                    .locals
                    .entry(current)
                    .or_insert_with(|| Fact::buffer(None, None));
                let Fact::Buffer { contents, .. } = fact else { break };
                *contents = Some(value.clone());
                // A full view covers exactly the parent. A proper subrange
                // leaves an independent prefix or suffix in that parent.
                let Some(loan) = loans[current] else { break };
                if loan.bounds.is_none() || loan.owner.index.is_some() {
                    break;
                }
                let parent = extent_owner(f, loan.owner.slot, loans);
                if !self.same_length(current, parent) {
                    break;
                }
                current = parent;
            }
        }
        count
    }

    fn same_length(&self, a: Slot, b: Slot) -> bool {
        match (self.buffer(a).0, self.buffer(b).0) {
            (Some(n), Some(m)) => n == m,
            _ => {
                self.length_source(a) == self.length_source(b)
                    || matches!(
                        (self.sizes(a).length, self.sizes(b).length),
                        (Some(x), Some(y)) if x.value == y.value
                    )
            }
        }
    }

    // Follow only actual loans. An independent clone can share the
    // length of another buffer without sharing any of its storage.
    fn sequence_origin(&self, f: &Function, slot: Slot, loans: &[Option<Loan>]) -> (Slot, i64) {
        let mut current = slot;
        let mut offset = 0_i64;
        while let Some(loan) = loans[current] {
            if loan.bounds.is_none() || loan.owner.index.is_some() {
                break;
            }
            let parent = extent_owner(f, loan.owner.slot, loans);
            // A successful view as long as its parent covers the whole
            // parent. Otherwise, keep an unknown start as a local base.
            if !self.same_length(current, parent) {
                let Some(Fact::Buffer { start: Some(skip), .. }) = self.locals.get(&current) else { break };
                let Some(sum) = offset.checked_add(*skip) else { break };
                offset = sum;
            }
            current = parent;
        }
        (current, offset)
    }

    pub(super) fn sequence_result(
        &self,
        name: &str,
        args: &[Argument],
        at: Span,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<Fact> {
        use search::Input::{Bytes, Zeroes};
        use search::Operation::*;
        if let Some(direction) = ByteSearch::resolve(name) {
            return self.find_byte(direction, args, at, f, loans);
        }
        let op = search::Operation::resolve(name)?;
        let [data, part] = args else { return None };
        let input = self.known_bytes(data, f, loans);
        let needle = self.known_bytes(part, f, loans);
        if let (Some(bytes), Some(pattern)) = (input, needle) {
            if let Some(value) = op.known(bytes, pattern) {
                return Some(Fact::Integer(value));
            }
        }
        // Searching a sequence for itself has one match at zero,
        // including when both are empty. Keep the descriptor of a
        // subrange distinct and preserve field numbers within records.
        if let (Argument::Borrow(a, false, _), Argument::Borrow(b, false, _)) = (data, part) {
            let same = match (a.index, b.index) {
                (None, None) => {
                    let a = extent_owner(f, a.slot, loans);
                    let b = extent_owner(f, b.slot, loans);
                    let both_zero = matches!((input, needle), (Some(Zeroes(_)), Some(Zeroes(_))));
                    self.same_length(a, b)
                        && (both_zero
                            || self.sequence_origin(f, a, loans)
                                == self.sequence_origin(f, b, loans))
                }
                (Some(Operand::Literal(i)), Some(Operand::Literal(j))) => {
                    a.slot == b.slot && i == j
                }
                _ => false,
            };
            if same {
                return Some(Fact::Integer(i64::from(matches!(op, Count))));
            }
        }

        // Shared fields in the same record may have different lengths.
        let dimensions = |arg: &Argument| match arg {
            Argument::StaticString(text) => Some((None, Some(text.len() as i64), None)),
            Argument::Borrow(p, false, _) if p.index.is_none() => {
                let slot = extent_owner(f, p.slot, loans);
                let (len, cap) = self.buffer(slot);
                Some((Some(slot), len, cap))
            }
            _ => None,
        };
        let (pattern, size, _) = dimensions(part)?;
        if size == Some(0) && matches!(op, Index) {
            return Some(Fact::Integer(0));
        }
        let (source, len, cap) = dimensions(data)?;
        if size == Some(0) && matches!(op, LastIndex) {
            return Some(self.bound_fact(source?, false, at));
        }
        // A zero byte is one code point. With an empty pattern the
        // count includes both ends. A one-byte pattern can also use
        // the length directly, including when the input is empty.
        if matches!(input, Some(Zeroes(None))) {
            let delta = match (op, needle) {
                (Count, Some(Bytes([]))) => Some(1),
                (Count, Some(Bytes([0]) | Zeroes(Some(1)))) => Some(0),
                (LastIndex, Some(Bytes([0]) | Zeroes(Some(1)))) => Some(-1),
                _ => None,
            };
            if let Some(delta) = delta {
                return self.bound_fact(source?, false, at).shifted(delta);
            }
        }
        // Compare depends on the first unequal byte. Equal lengths alone
        // cannot prove the order or the number of UTF-8 boundaries.
        if matches!(op, Compare) {
            return match (len, size) {
                (Some(0), Some(n)) if n > 0 => Some(Fact::Integer(-1)),
                (Some(n), Some(0)) if n > 0 => Some(Fact::Integer(1)),
                _ => None,
            };
        }
        let too_long = match (len.or(cap), size) {
            (Some(max), Some(n)) => n > max,
            _ => match (source, pattern) {
                (Some(a), Some(b)) => {
                    self.reaches_extent(self.length_source(a), b, false, -1)
                        || matches!(self.length_source(b), Extent::Offset { owner, offset, .. }
                        if offset > 0 && owner == a)
                }
                _ => false,
            },
        };
        too_long.then_some(Fact::Integer(if matches!(op, Count) { 0 } else { -1 }))
    }

    fn find_byte(
        &self,
        search: ByteSearch,
        args: &[Argument],
        at: Span,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<Fact> {
        let [input, Argument::Value(value, Ty::Int, _)] = args else { return None };
        let bytes = self.known_bytes(input, f, loans)?;
        let needle = self.number(*value).and_then(|n| u8::try_from(n).ok());
        if let Some(n) = bytes.find_byte(search, needle) {
            return Some(Fact::Integer(n));
        }
        if let (
            ByteSearch::Last,
            search::Input::Zeroes(None),
            Some(0),
            Argument::Borrow(p, false, _),
        ) = (search, bytes, needle, input)
        {
            let owner = extent_owner(f, p.slot, loans);
            return self.bound_fact(owner, false, at).shifted(-1);
        }
        None
    }
}
