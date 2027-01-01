//! Propagate bundled sequence operation results into the bounds analysis.
use super::*;

impl Members {
    // A one-byte match cannot overlap another one. The uncovered
    // positions count as a single run, including on very large buffers.
    fn count_byte(&self, offset: i64, len: i64, needle: u8) -> Option<i64> {
        if offset < 0 || !(0..=MAX_CAP).contains(&len) {
            return None;
        }
        let mut remaining = len;
        let mut hits = 0;
        let needle = i64::from(needle);
        for (_, &value) in self.values.range(offset..offset.checked_add(len)?) {
            remaining -= 1;
            hits += i64::from(value? == needle);
        }
        if remaining != 0 && self.default? == needle {
            hits += remaining;
        }
        Some(hits)
    }

    // Search in the requested order. A gap between edits represents a
    // single run of the default, whatever its length. Stop at the first
    // unknown byte only if it could change the answer.
    fn find_byte(&self, offset: i64, len: i64, direction: ByteSearch, needle: u8) -> Option<i64> {
        if offset < 0 || !(0..=MAX_CAP).contains(&len) {
            return None;
        }
        let end = offset.checked_add(len)?;
        let mut edits = self.values.range(offset..end);
        let backwards = matches!(direction, ByteSearch::Last);
        let mut next = if backwards { end - 1 } else { offset };
        let needle = i64::from(needle);
        while (offset..end).contains(&next) {
            let edit = if backwards {
                edits.next_back()
            } else {
                edits.next()
            };
            if edit.map(|(&i, _)| i) != Some(next) && self.default? == needle {
                return Some(next - offset);
            }
            let Some((&i, &value)) = edit else {break};
            if value? == needle {
                return Some(i - offset);
            }
            next = if backwards { i - 1 } else { i + 1 };
        }
        Some(-1)
    }
}

impl Contents {
    // A transfer between two literal windows can update the backing bytes
    // without interpreting a partially copied UTF-8 scalar as text.
    fn replace_bytes(
        contents: &mut Option<Self>,
        len: Option<i64>,
        offset: i64,
        source: &Rc<KnownBytes>,
        prefix: &[u8],
        limit: usize,
    ) {
        if offset == 0 && len == Some(prefix.len() as i64) {
            *contents = Some(Self::Literal(Rc::clone(source)));
            return;
        }
        if let Some(Self::Literal(data)) = contents {
            let start = usize::try_from(offset)
                .ok()
                .and_then(|i| data.offset.checked_add(i));
            if let Some(lo) = start {
                if let Some(hi) = lo
                    .checked_add(prefix.len())
                    .filter(|&end| end <= data.bytes.len())
                {
                    let dest = Rc::make_mut(data);
                    if !dest.unknown.is_empty() {
                        Rc::make_mut(&mut dest.unknown).retain(|i| !(lo..hi).contains(i));
                    }
                    Rc::make_mut(&mut dest.bytes)[lo..hi].copy_from_slice(prefix);
                    return;
                }
            }
            *contents = None;
            return;
        }
        // Keep the implicit fill outside the interval. Explicitly track
        // only deviations from it, so the allocation size is irrelevant.
        let mut words = contents
            .as_ref()
            .and_then(|data| data.relative_words(len))
            .unwrap_or_default();
        for (i, &byte) in prefix.iter().enumerate() {
            let Some(pos) = offset.checked_add(i as i64) else {
                *contents = None;
                return;
            };
            words.write(pos, Some(i64::from(byte)));
            if words.values.len() > limit {
                *contents = None;
                return;
            }
        }
        *contents = Self::from_words(words, limit);
    }

    // A partial literal does not have a single sparse default. Transfer
    // known bytes and holes together when either side uses this storage.
    fn copy_byte_values(
        dest: &mut Option<Self>,
        len: Option<i64>,
        start: i64,
        source: Option<&Self>,
        count: i64,
        limit: usize,
    ) {
        let literal =
            matches!(dest, Some(Self::Literal(_))) || matches!(source, Some(Self::Literal(_)));
        let small = matches!(usize::try_from(count), Ok(n) if n <= limit);
        if !literal || !small || (start == 0 && len == Some(count)) {
            // Keep full copies shared and large sparse transfers bounded.
            *dest = Self::replace_words(dest.as_ref(), len, start, source, count, limit);
            return;
        }
        for i in 0..count {
            let Some(index) = start.checked_add(i) else {
                *dest = None;
                return;
            };
            let byte = match source {
                Some(Self::Literal(data)) => data.byte(i).map(i64::from),
                Some(Self::Zeroes) => Some(0),
                Some(Self::Words { values, offset }) => {
                    offset.checked_add(i).and_then(|at| values.get(at))
                }
                None => None,
            };
            Self::store_element(dest, index, byte, false);
        }
        if matches!(dest, Some(Self::Words { values, .. }) if values.values.len() > limit) {
            *dest = None;
        }
    }

    fn sorted_words(&self, count: i64, limit: usize) -> Option<Self> {
        let words = self.relative_words(Some(count))?;
        let gaps = count.checked_sub(i64::try_from(words.values.len()).ok()?)?;
        if gaps > 0 && words.default.is_none() {
            return None;
        }
        // An absent default is harmless when all positions are explicit.
        // Put the implicit run between smaller and larger explicit values.
        let default = words.default.unwrap_or(0);
        let mut entries: Vec<_> = words.values.into_values().collect::<Option<_>>()?;
        entries.sort_unstable();
        let mut sorted = Members {
            default: Some(default),
            ..Members::default()
        };
        for (i, value) in entries.into_iter().enumerate() {
            let offset = if value < default { 0 } else { gaps };
            sorted.write(offset + i as i64, Some(value));
        }
        Self::from_words(sorted, limit)
    }

    fn reverse_words(
        &self,
        len: Option<i64>,
        start: i64,
        count: i64,
        limit: usize,
    ) -> Option<Self> {
        let end = start.checked_add(count)?;
        let mut words = self.relative_words(len)?;
        // The implicit default stays in place. Reflect the overrides,
        // including unknown writes that mask a zero, only within the view.
        words.values = words
            .values
            .into_iter()
            .map(|(i, value)| {
                let position = if (start..end).contains(&i) {
                    end - 1 - (i - start)
                } else {
                    i
                };
                (position, value)
            })
            .collect();
        Self::from_words(words, limit)
    }

    fn replace_words(
        dest: Option<&Self>,
        len: Option<i64>,
        start: i64,
        source: Option<&Self>,
        count: i64,
        limit: usize,
    ) -> Option<Self> {
        if start == 0 && len == Some(count) {
            return source.cloned();
        }
        let end = start.checked_add(count)?;
        if count <= 0 || end > len.unwrap_or(MAX_CAP) {
            return None;
        }
        let mut words = dest.and_then(|d| d.relative_words(len)).unwrap_or_default();
        let input = source
            .and_then(|s| s.relative_words(Some(count)))
            .unwrap_or_default();
        // Remove every stale position in the written interval, including
        // edits that a default zero in the source will overwrite.
        words.values.retain(|i, _| !(start..end).contains(i));
        if words.default != input.default {
            // A small transfer can mask the destination default explicitly.
            // For huge mixed regions keep only individually proven elements.
            if matches!(usize::try_from(count), Ok(n) if n <= limit) {
                for i in 0..count {
                    words.write(start + i, input.get(i));
                }
                return Self::from_words(words, limit);
            }
            words.default = None;
            words.values.retain(|_, value| value.is_some());
        }
        for (i, value) in input.values {
            words.write(start + i, value);
        }
        Self::from_words(words, limit)
    }
}

impl State {
    pub(super) fn reorder_elements(
        &mut self,
        f: &Function,
        owner: Slot,
        count: i64,
        name: &str,
        loans: &[Option<Loan>],
    ) {
        // A zero- or one-element view is unchanged even at an unknown offset.
        if count <= 1 {
            return;
        }
        if name == "slices.Reverse" {
            self.update_words(f, owner, Some(0), loans, |contents, len, start| {
                *contents = contents
                    .as_ref()
                    .and_then(|known| known.reverse_words(len, start, count, f.code.len()));
            });
            return;
        }
        // A user comparator may choose any order. An unknown result still
        // only overwrites the sorted interval in each enclosing descriptor.
        let sorted = if name == "slices.Sort" {
            self.contents(owner)
                .and_then(|known| known.sorted_words(count, f.code.len()))
        } else {
            None
        };
        self.update_words(f, owner, Some(0), loans, |contents, len, start| {
            *contents = Contents::replace_words(
                contents.as_ref(),
                len,
                start,
                sorted.as_ref(),
                count,
                f.code.len(),
            );
        });
    }

    fn sparse_bytes(
        &self,
        input: &Argument,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<(&Members, i64, i64)> {
        let Argument::Borrow(p, false, _) = input else { return None };
        if p.index.is_some() {
            return None;
        }
        let owner = extent_owner(f, p.slot, loans);
        let Contents::Words { values, offset } = self.contents(owner)? else { return None };
        Some((values, *offset, self.buffer(owner).0?))
    }

    fn partial_position(
        &self,
        input: &Argument,
        direction: ByteSearch,
        pattern: search::Input<'_>,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<i64> {
        use search::Input::Bytes;
        let Argument::Borrow(p, false, _) = input else { return None };
        if p.index.is_some() {
            return None;
        }
        let owner = extent_owner(f, p.slot, loans);
        let len = self.buffer(owner).0?;
        match self.contents(owner)? {
            Contents::Words { values, offset } => {
                values.find_byte(*offset, len, direction, pattern.single()?)
            }
            Contents::Zeroes => None,
            Contents::Literal(data) => {
                // The whole match must fit before the first unknown byte
                // in search order. A miss in the known span is inconclusive.
                let start = data.offset;
                let end = start.checked_add(usize::try_from(len).ok()?)?;
                let mut holes = data.unknown.range(start..end);
                let (lo, hi, op) = match direction {
                    ByteSearch::First => (start, *holes.next()?, search::Operation::Index),
                    ByteSearch::Last => {
                        (*holes.next_back()? + 1, end, search::Operation::LastIndex)
                    }
                };
                let span = Bytes(data.bytes.get(lo..hi)?);
                let pos = match pattern.single() {
                    Some(needle) => span.find_byte(direction, Some(needle))?,
                    None => op.known(span, pattern)?,
                };
                if pos < 0 {
                    return None;
                }
                i64::try_from(lo - start).ok()?.checked_add(pos)
            }
        }
    }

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
                    Contents::Literal(data) => data.interval((*len)?).map(Bytes),
                    Contents::Words { .. } => None,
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
        if let (Some(Fact::Integer(n)), Ty::Buffer(Element::Int), Argument::Borrow(p, false, _)) =
            (&count, f.locals[dst].ty, source)
        {
            let input = self.contents(extent_owner(f, p.slot, loans)).cloned();
            self.update_words(f, dst, Some(0), loans, |contents, len, offset| {
                *contents = Contents::replace_words(
                    contents.as_ref(),
                    len,
                    offset,
                    input.as_ref(),
                    *n,
                    f.code.len(),
                );
            });
            return count;
        }
        let copied = match source {
            Argument::StaticString(text) if full || matches!(count, Some(Fact::Integer(_))) => {
                Some(Contents::Literal(Rc::new(KnownBytes {
                    bytes: Rc::new(text.as_bytes().to_vec()),
                    unknown: Rc::default(),
                    is_text: false,
                    offset: 0,
                    at,
                })))
            }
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
                    Some(Contents::Literal(data)) if data.is_text => {
                        Some(Contents::Literal(Rc::new(KnownBytes {
                            is_text: false,
                            ..(**data).clone()
                        })))
                    }
                    known => known.cloned(),
                }
            }
            _ => None,
        };
        if let (Some(Fact::Integer(n)), Some(Contents::Literal(data))) = (&count, &copied) {
            if let Some(prefix) = data.interval(*n) {
                self.update_words(f, dst, Some(0), loans, |contents, len, offset| {
                    Contents::replace_bytes(contents, len, offset, data, prefix, f.code.len());
                });
                return count;
            }
        }
        if let (Some(Fact::Integer(n)), Ty::Buffer(Element::Byte)) = (&count, f.locals[dst].ty) {
            // Sparse, zero and unknown sources all replace a prefix of known
            // size. Unknown writes must mask earlier values inside that prefix.
            self.update_words(f, dst, Some(0), loans, |contents, len, offset| {
                Contents::copy_byte_values(
                    contents,
                    len,
                    offset,
                    copied.as_ref(),
                    *n,
                    f.code.len(),
                );
            });
            return count;
        }
        self.forget_contents(dst, loans);
        if let Some(value) = copied.filter(|_| full) {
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

    // Yield an exclusive end and element value per run. Even a zero fill
    // with the largest legal length costs one step per gap between edits.
    fn element_runs(
        &self,
        owner: Slot,
        len: i64,
    ) -> Option<impl Iterator<Item = (i64, Option<i64>)> + '_> {
        if !(0..=MAX_CAP).contains(&len) {
            return None;
        }
        let contents = self.contents(owner);
        let (offset, default, edits) = match contents {
            Some(Contents::Words { values, offset }) => {
                let end = offset.checked_add(len)?;
                (
                    *offset,
                    values.default,
                    Some(values.values.range(*offset..end)),
                )
            }
            Some(Contents::Zeroes) => (0, Some(0), None),
            _ => (0, None, None),
        };
        let mut edits = edits.into_iter().flatten().peekable();
        let mut cursor = 0;
        Some(std::iter::from_fn(move || {
            if cursor >= len {
                return None;
            }
            // A literal supplies one byte per step. Only the shared
            // prefix is visited, so a huge sparse peer stays compact.
            if let Some(Contents::Literal(data)) = contents {
                let value = data.byte(cursor).map(i64::from);
                cursor += 1;
                return Some((cursor, value));
            }
            let next = edits.peek().map_or(len, |(i, _)| **i - offset);
            if cursor < next {
                cursor = next;
                return Some((cursor, default));
            }
            let (_, value) = edits.next()?;
            cursor += 1;
            Some((cursor, *value))
        }))
    }

    pub(super) fn insertion_position(
        &self,
        args: &[Argument],
        at: Span,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<(Fact, Option<bool>)> {
        let [Argument::Borrow(p, false, _), Argument::Value(x, Ty::INT, _)] = args else {return None};
        let owner = extent_owner(f, p.slot, loans);
        let (len, cap) = self.buffer(owner);
        if len == Some(0) || cap == Some(0) {
            return Some((Fact::Integer(0), Some(false)));
        }
        let target = self.number(*x)?;
        if matches!(self.contents(owner), Some(Contents::Zeroes)) {
            return Some(match target.cmp(&0) {
                std::cmp::Ordering::Less => (Fact::Integer(0), Some(false)),
                std::cmp::Ordering::Equal => (Fact::Integer(0), len.map(|n| n > 0)),
                std::cmp::Ordering::Greater => (self.bound_fact(owner, false, at), Some(false)),
            });
        }

        // The insertion point follows the last strictly smaller run. Verify
        // the entire ordering, including the suffix after a possible match.
        let mut pos = 0;
        let mut found = false;
        let mut previous = i64::MIN;
        for (end, value) in self.element_runs(owner, len?)? {
            let current = value?;
            if current < previous {
                return None;
            }
            previous = current;
            match current.cmp(&target) {
                std::cmp::Ordering::Less => pos = end,
                std::cmp::Ordering::Equal => found = true,
                std::cmp::Ordering::Greater => {}
            }
        }
        Some((Fact::Integer(pos), Some(found)))
    }

    fn compare_elements(
        &self,
        a: Slot,
        b: Slot,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<i64> {
        let lengths = self.buffer(a).0.zip(self.buffer(b).0);
        // Two views starting at the same element have a common prefix of
        // the shorter length, even when their elements come from a caller.
        let zero = |s| matches!(self.contents(s), Some(Contents::Zeroes));
        if (zero(a) && zero(b))
            || self.sequence_origin(f, a, loans) == self.sequence_origin(f, b, loans)
        {
            if self.same_length(a, b) {
                return Some(0);
            }
            let (n, m) = lengths?;
            return Some(n.cmp(&m) as i64);
        }
        let (n, m) = lengths?;
        let common = n.min(m);
        let mut left = self.element_runs(a, common)?.peekable();
        let mut right = self.element_runs(b, common)?.peekable();
        // Stop at the first unequal element. Consume only the run that
        // ended, so a sparse update cannot skip an earlier edit on the other side.
        while let (Some(&(i, x)), Some(&(j, y))) = (left.peek(), right.peek()) {
            let order = x?.cmp(&y?);
            if !order.is_eq() {
                return Some(order as i64);
            }
            if i <= j {
                left.next();
            }
            if j <= i {
                right.next();
            }
        }
        Some(n.cmp(&m) as i64)
    }

    fn integer_result(
        &self,
        name: &str,
        args: &[Argument],
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<i64> {
        let Argument::Borrow(p, false, _) = args.first()? else {return None};
        let owner = extent_owner(f, p.slot, loans);
        let (len, cap) = self.buffer(owner);
        let zeroes = matches!(self.contents(owner), Some(Contents::Zeroes));
        match name {
            "slices.Compare" => {
                let Argument::Borrow(q, false, _) = args.get(1)? else {return None};
                self.compare_elements(owner, extent_owner(f, q.slot, loans), f, loans)
            }
            "slices.Index" | "slices.IndexFunc" => {
                if len == Some(0) || cap == Some(0) {
                    return Some(-1);
                }
                let Argument::Value(x, Ty::INT, _) = args.get(1)? else {return None};
                let target = self.number(*x)?;
                if zeroes && target != 0 {
                    return Some(-1);
                }
                let mut start = 0;
                for (end, value) in self.element_runs(owner, len?)? {
                    // An earlier unknown element could be the first match.
                    if value? == target {
                        return Some(start);
                    }
                    start = end;
                }
                Some(-1)
            }
            "slices.Min" | "slices.Max" => {
                // Validation rejects a known empty input at the call itself.
                if zeroes {
                    return Some(0);
                }
                let mut runs = self.element_runs(owner, len?)?;
                let mut best = runs.next()?.1?;
                for (_, value) in runs {
                    best = if name == "slices.Min" {
                        best.min(value?)
                    } else {
                        best.max(value?)
                    };
                }
                Some(best)
            }
            _ => None,
        }
    }

    // Shared fields in the same record may have different lengths.
    pub(super) fn dimensions(
        &self,
        arg: &Argument,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<(Option<Slot>, Option<i64>, Option<i64>)> {
        match arg {
            Argument::StaticString(text) => Some((None, Some(text.len() as i64), None)),
            Argument::Borrow(p, false, _) if p.index.is_none() => {
                let slot = extent_owner(f, p.slot, loans);
                let (len, cap) = self.buffer(slot);
                Some((Some(slot), len, cap))
            }
            _ => None,
        }
    }

    // Compute in a wider type so a wrapped product cannot appear to fit.
    // The result is an independent owner, even when no matches are replaced.
    pub(super) fn transform_size(
        &self,
        name: &str,
        args: &[Argument],
        at: Span,
        f: &Function,
        loans: &[Option<Loan>],
    ) -> Option<i128> {
        let len = |arg| self.dimensions(arg, f, loans)?.1.map(i128::from);
        let (src, old, new, limit) = match (name, args) {
            ("strings.Repeat" | "bytes.Repeat", [src, Argument::Value(n, Ty::INT, _)]) => {
                let count = self.number(*n);
                if count == Some(0) || len(src) == Some(0) {
                    return Some(0);
                }
                return Some(len(src)? * i128::from(count?));
            }
            ("strings.ToValidUTF8", [src, _]) => return len(src),
            (
                "strings.Replace" | "bytes.Replace",
                [src, old, new, Argument::Value(n, Ty::INT, _)],
            ) => (src, old, new, self.number(*n)),
            ("strings.ReplaceAll" | "bytes.ReplaceAll", [src, old, new]) => {
                (src, old, new, Some(-1))
            }
            _ => return None,
        };
        let size = len(src)?;
        if limit == Some(0) {
            return Some(size);
        }
        let count = if name.starts_with("strings.") {
            "strings.Count"
        } else {
            "bytes.Count"
        };
        let Fact::Integer(matches) = self.sequence_result(count, &args[..2], at, f, loans)? else { return None };
        if matches == 0 {
            return Some(size);
        }
        let growth = len(new)? - len(old)?;
        if growth == 0 {
            return Some(size);
        }
        let limit = limit?;
        let used = if limit < 0 {
            matches
        } else {
            limit.min(matches)
        };
        Some(size + i128::from(used) * growth)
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
        if name.starts_with("slices.") {
            return self.integer_result(name, args, f, loans).map(Fact::Integer);
        }
        if let Some(direction) = ByteSearch::resolve(name) {
            return self.find_byte(direction, args, at, f, loans);
        }
        let op = search::Operation::resolve(name)?;
        let [data, part] = args else { return None };
        let input = self.known_bytes(data, f, loans);
        // Expose a one-byte sparse pattern to the ordinary literal and
        // zero-fill paths as well, without expanding its backing buffer.
        let unit = match self.sparse_bytes(part, f, loans) {
            Some((values, offset, 1)) => values.get(offset).and_then(|v| u8::try_from(v).ok()),
            _ => None,
        };
        let needle = match &unit {
            Some(value) => Some(Bytes(std::slice::from_ref(value))),
            None => self.known_bytes(part, f, loans),
        };
        if let (Some(bytes), Some(pattern)) = (input, needle) {
            if let Some(value) = op.known(bytes, pattern) {
                return Some(Fact::Integer(value));
            }
        }
        if let Some(pattern) = needle {
            let result = match op {
                Index => self.partial_position(data, ByteSearch::First, pattern, f, loans),
                LastIndex => self.partial_position(data, ByteSearch::Last, pattern, f, loans),
                Count => self
                    .sparse_bytes(data, f, loans)
                    .and_then(|(values, offset, len)| {
                        values.count_byte(offset, len, pattern.single()?)
                    }),
                Compare => None,
            };
            if let Some(value) = result {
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

        let (pattern, size, _) = self.dimensions(part, f, loans)?;
        if size == Some(0) && matches!(op, Index) {
            return Some(Fact::Integer(0));
        }
        let (source, len, cap) = self.dimensions(data, f, loans)?;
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
            if let ("bytes.Compare", Some(a), Some(b)) = (name, source, pattern) {
                return self.compare_elements(a, b, f, loans).map(Fact::Integer);
            }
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
        let [input, Argument::Value(value, Ty::INT, _)] = args else { return None };
        let needle = self.number(*value).and_then(|n| u8::try_from(n).ok());
        let Some(bytes) = self.known_bytes(input, f, loans) else {
            let bytes = [needle?];
            return self.partial_position(input, search, search::Input::Bytes(&bytes), f, loans).map(Fact::Integer);
        };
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
