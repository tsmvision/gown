//! Reject accesses proven invalid before emitting IR. The runtime still checks
//! every dynamic access, including cases where the compiler lacks a fact.
mod byte_buffer;
mod cut;
mod sequences;
mod slice_edits;
mod varint;
use super::interval::Upper;
use super::*;
use crate::{Diagnostic, Element, Op, Ty};
use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

// Matches the element count limit used by @buf.make and @buf.append.
const MAX_CAP: i64 = i64::MAX / 8;

#[derive(Clone, Copy)]
struct ByteOrder {
    little: bool,
    bytes: i64,
}

impl ByteOrder {
    fn resolve(name: &str, op: &str) -> Option<Self> {
        let (order, method) = name.strip_prefix("binary.")?.split_once('.')?;
        let little = match order {
            "LittleEndian" => true,
            "BigEndian" => false,
            _ => return None,
        };
        let bytes = match method.strip_prefix(op)? {
            "16" => 2,
            "32" => 4,
            "64" => 8,
            _ => return None,
        };
        Some(Self { little, bytes })
    }
    fn reader(name: &str) -> Option<Self> {
        Self::resolve(name, "Uint")
    }
    fn writer(name: &str) -> Option<Self> {
        Self::resolve(name, "PutUint")
    }
    fn appender(name: &str) -> Option<Self> {
        Self::resolve(name, "AppendUint")
    }

    fn shift(self, i: i64) -> i64 {
        8 * if self.little { i } else { self.bytes - 1 - i }
    }
    fn encode(self, value: Option<i64>, i: i64) -> Option<i64> {
        Some((value? >> self.shift(i)) & 255)
    }
    fn decode(self, contents: &Contents) -> Option<i64> {
        // Read just the requested prefix. Adjacent unknown bytes have no
        // effect. Preserve the high bit of a uint64 in the MIR bit pattern.
        let mut value = 0;
        for i in 0..self.bytes {
            let byte = contents.byte(i)?;
            value |= i64::from(byte) << self.shift(i);
        }
        Some(value)
    }
}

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

    fn uniform(&self, offset: i64, len: i64) -> Option<i64> {
        if len <= 0 {
            return None;
        }
        let first = self.get(offset)?;
        // Entries outside a subrange belong to adjacent elements.
        let mut written = 0;
        for (_, value) in self.values.range(offset..offset.checked_add(len)?) {
            if *value != Some(first) {
                return None;
            }
            written += 1;
        }
        (written == len || self.default == Some(first)).then_some(first)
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

// No entry in a partial map means unknown. After a deletion, the key is
// definitely missing even when the rest of the map came from a caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry {
    Missing,
    Present(Option<i64>),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct MapFacts {
    // A join can agree on the number of entries without agreeing on names.
    // 'present' counts the individually identified subset of 'minimum'.
    minimum: usize,
    exact: bool,
    present: usize,
    entries: BTreeMap<String, Entry>,
}

impl MapFacts {
    fn empty() -> Self {
        Self {
            exact: true,
            ..Self::default()
        }
    }

    fn complete(&self) -> bool {
        self.exact && self.present == self.minimum
    }

    fn get(&self, key: &str) -> Option<Entry> {
        self.entries
            .get(key)
            .copied()
            .or(self.complete().then_some(Entry::Missing))
    }

    fn set(&mut self, key: &str, entry: Entry) {
        let old = self.get(key);
        match (old, entry) {
            (Some(Entry::Missing), Entry::Present(_)) => self.minimum += 1,
            (Some(Entry::Present(_)), Entry::Missing) => self.minimum -= 1,
            // An unidentified key might already be among the counted keys.
            (None, Entry::Present(_)) => self.exact = false,
            (None, Entry::Missing) => {
                self.exact = false;
                self.minimum = self.minimum.saturating_sub(1);
            }
            _ => {}
        }
        if matches!(old, Some(Entry::Present(_))) {
            self.present -= 1;
        }
        if matches!(entry, Entry::Present(_)) {
            self.present += 1;
        }
        self.minimum = self.minimum.max(self.present);
        if self.complete() && entry == Entry::Missing {
            self.entries.remove(key);
        } else {
            self.entries.insert(key.to_string(), entry);
        }
    }

    fn copy_from(&mut self, src: &Self) {
        if self.exact && self.minimum == 0 {
            self.clone_from(src);
            return;
        }
        if !src.complete() {
            // Copy can overwrite values but cannot remove destination keys.
            self.exact = false;
            self.entries.retain(|key, value| {
                if src.get(key) == Some(Entry::Missing) {
                    return true;
                }
                if let Entry::Present(n) = value {
                    *n = None;
                    return true;
                }
                false
            });
        }
        for (key, &entry) in &src.entries {
            if matches!(entry, Entry::Present(_)) {
                self.set(key, entry);
            }
        }
        self.minimum = self.minimum.max(src.minimum);
    }

    fn intersection(&self, other: &Self) -> Self {
        let mut common = Self {
            minimum: self.minimum.min(other.minimum),
            exact: self.exact && other.exact && self.minimum == other.minimum,
            ..Self::default()
        };
        for key in self.entries.keys().chain(other.entries.keys()) {
            if common.entries.contains_key(key) {
                continue;
            }
            let entry = match (self.get(key), other.get(key)) {
                (Some(a), Some(b)) if a == b => a,
                (Some(Entry::Present(_)), Some(Entry::Present(_))) => Entry::Present(None),
                _ => continue,
            };
            common.present += usize::from(matches!(entry, Entry::Present(_)));
            common.entries.insert(key.clone(), entry);
        }
        common
    }
}

// Equal lengths do not imply equal spare capacity. Keep the origin
// of a dynamic size separate from both storage identity and numeric facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Extent {
    Length(Slot),
    Capacity(Slot),
    // A successful allocation with a positive offset has not wrapped.
    Offset {
        owner: Slot,
        capacity: bool,
        offset: i64,
    },
}

impl Extent {
    fn owner(self) -> Slot {
        match self {
            Self::Length(slot) | Self::Capacity(slot) => slot,
            Self::Offset { owner, .. } => owner,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Scalar {
    slot: Slot,
    offset: i64,
}

impl Scalar {
    fn rebase(self, saved: Option<Self>) -> Option<Self> {
        // Express x + j relative to the surviving copy of x + k.
        let base = saved?;
        Some(Self {
            slot: base.slot,
            offset: self.offset.checked_sub(base.offset)?,
        })
    }

    fn excess(self, other: Self) -> Option<i64> {
        if self.slot != other.slot {
            return None;
        }
        self.offset
            .checked_sub(other.offset)
            .filter(|delta| *delta > 0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SizeOrigin {
    Make,
    Slice,
    SavedLength,
    Append,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SizeArgument {
    value: Scalar,
    at: Span,
    origin: SizeOrigin,
}

// Scalar arguments can change independently of one another and of the
// buffer used by a clone. A branch may keep just one of the two values.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Sizes {
    length: Option<SizeArgument>,
    capacity: Option<SizeArgument>,
}

impl Sizes {
    fn replace(&mut self, slot: Slot, saved: Option<Scalar>) {
        for arg in [&mut self.length, &mut self.capacity] {
            if let Some(old) = *arg {
                if old.value.slot == slot {
                    *arg = old
                        .value
                        .rebase(saved)
                        .map(|value| SizeArgument { value, ..old });
                }
            }
        }
    }

    fn intersect(&mut self, other: Self) -> bool {
        let mut changed = false;
        for (known, incoming) in [
            (&mut self.length, other.length),
            (&mut self.capacity, other.capacity),
        ] {
            if known.is_some() && known.map(|x| x.value) != incoming.map(|x| x.value) {
                *known = None;
                changed = true;
            }
        }
        changed
    }
}

// Retain a literal snapshot through moves, clones and nested views.
// A known write detaches the modified copy. Unknown bytes can switch it
// to sparse values without retaining stale literal search results.
#[derive(Clone, Debug, Eq, PartialEq)]
struct KnownBytes {
    bytes: Rc<Vec<u8>>,
    // Absolute offsets into the same backing literal as `bytes`. A dynamic
    // store hides only its destination, including through nested views.
    unknown: Rc<BTreeSet<usize>>,
    is_text: bool,
    offset: usize,
    at: Span,
}

impl KnownBytes {
    fn interval(&self, len: i64) -> Option<&[u8]> {
        let end = self.offset.checked_add(usize::try_from(len).ok()?)?;
        if self.unknown.range(self.offset..end).next().is_some() {
            return None;
        }
        self.bytes.get(self.offset..end)
    }

    fn byte(&self, index: i64) -> Option<u8> {
        let pos = self.offset.checked_add(usize::try_from(index).ok()?)?;
        if self.unknown.contains(&pos) {
            return None;
        }
        self.bytes.get(pos).copied()
    }

    fn store(&mut self, pos: usize, value: Option<u8>, append: bool) {
        if append {
            // A clone of a subrange can retain a hidden suffix. Discard
            // both its bytes and its unknown positions before appending.
            let bytes = Rc::make_mut(&mut self.bytes);
            bytes.truncate(pos);
            bytes.push(value.unwrap_or(0));
            if !self.unknown.is_empty() {
                Rc::make_mut(&mut self.unknown).split_off(&pos);
            }
        } else if let Some(byte) = value {
            Rc::make_mut(&mut self.bytes)[pos] = byte;
        }
        if value.is_none() {
            Rc::make_mut(&mut self.unknown).insert(pos);
        } else if self.unknown.contains(&pos) {
            Rc::make_mut(&mut self.unknown).remove(&pos);
        }
    }
}

// An allocation can exceed the host compiler's address space. Keep a
// uniform zero fill independent of its size, even for dynamic views.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Contents {
    Literal(Rc<KnownBytes>),
    Words { values: Rc<Members>, offset: i64 },
    Zeroes,
}

impl Contents {
    fn byte(&self, i: i64) -> Option<u8> {
        match self {
            Self::Zeroes => Some(0),
            Self::Literal(data) => data.byte(i),
            Self::Words { values, offset } => {
                u8::try_from(values.get(offset.checked_add(i)?)?).ok()
            }
        }
    }

    // Count only proven writes. A padded block may end the stream early.
    // Skip CR and LF as the decoder does before interpreting offsets.
    fn base32_minimum(&self, len: i64, extended: bool) -> i64 {
        let (mut digits, mut padding, mut written) = (0, 0, 0);
        for i in 0..len {
            let Some(b) = self.byte(i) else { return written };
            if matches!(b, b'\r' | b'\n') {
                continue;
            }
            if b == b'=' && matches!(digits, 2 | 4 | 5 | 7) {
                padding += 1;
                if digits + padding > 8 {
                    return written;
                }
                continue;
            }
            let valid = if extended {
                matches!(b, b'0'..=b'9' | b'A'..=b'V')
            } else {
                matches!(b, b'A'..=b'Z' | b'2'..=b'7')
            };
            if padding != 0 || !valid {
                return written;
            }
            digits += 1;
            if digits == 8 {
                written += 5;
                digits = 0;
            }
        }
        if digits + padding == 8 {
            written += digits * 5 / 8;
        }
        written
    }

    // Invalid or unknown bytes may stop Decode before any further writes.
    // A completed padded group is written even if trailing data is corrupt.
    fn base64_minimum(&self, len: i64, url: bool, raw: bool) -> i64 {
        let mut digits = 0;
        let mut written = 0;
        let mut need_pad = false;
        for i in 0..len {
            let Some(b) = self.byte(i) else { return written };
            if matches!(b, b'\r' | b'\n') {
                continue;
            }
            if need_pad {
                return written + i64::from(b == b'=');
            }
            if !raw && b == b'=' && digits >= 2 {
                if digits == 3 {
                    return written + 2;
                }
                need_pad = true;
                continue;
            }
            let symbols = if url { b"-_" } else { b"+/" };
            if !b.is_ascii_alphanumeric() && !symbols.contains(&b) {
                return written;
            }
            digits += 1;
            if digits == 4 {
                written += 3;
                digits = 0;
            }
        }
        if raw && digits >= 2 {
            written += digits - 1;
        }
        written
    }

    // Every block needs five scratch bytes. Each preceding full block
    // advances by one for zero and five if any of its bytes is nonzero.
    // Count only proven nonzero groups and never expand sparse allocations.
    fn ascii85_minimum(len: i64, source: Option<&Self>) -> i64 {
        let preceding = (len - 1) / 4;
        let mut required = 5 + preceding;
        match source {
            Some(Self::Literal(data)) => {
                let available = data.bytes.len().saturating_sub(data.offset) / 4;
                for block in 0..preceding.min(available as i64) {
                    if (0..4).any(|i| data.byte(block * 4 + i).unwrap_or(0) != 0) {
                        required += 4;
                    }
                }
            }
            Some(Self::Words { values, offset }) => {
                let end = offset.saturating_add(preceding * 4);
                let mut last = None;
                for (&index, value) in values.values.range(*offset..end) {
                    let block = (index - offset) / 4;
                    if last != Some(block) && matches!(value, Some(n) if *n != 0) {
                        last = Some(block);
                        required += 4;
                    }
                }
            }
            Some(Self::Zeroes) | None => {}
        }
        required
    }

    // Use positions relative to this descriptor. A copied subrange may
    // still share a sparse table with entries on either side of the view.
    fn relative_words(&self, len: Option<i64>) -> Option<Members> {
        match self {
            Self::Zeroes => Some(Members {
                default: Some(0),
                ..Members::default()
            }),
            Self::Words { values, offset } => {
                let end = offset.checked_add(len.unwrap_or(MAX_CAP).max(0))?;
                Some(Members {
                    default: values.default,
                    values: values
                        .values
                        .range(*offset..end)
                        .map(|(i, v)| (i - offset, *v))
                        .collect(),
                })
            }
            Self::Literal(_) => None,
        }
    }

    fn common_words(&self, other: &Self, len: Option<i64>, limit: usize) -> Option<Self> {
        let (literal, incoming) = match (self, other) {
            (Self::Literal(a), b) | (b, Self::Literal(a)) => (a, b),
            _ => {
                let common = self
                    .relative_words(len)?
                    .intersection(&other.relative_words(len)?);
                return Self::from_words(common, limit);
            }
        };
        // String boundary diagnostics require a unique source literal.
        if literal.is_text || matches!(incoming, Self::Literal(b) if b.is_text) {
            return None;
        }
        // Iterate only the stored literal, even when the other view covers
        // a small interval of a very large sparse allocation.
        let n = usize::try_from(len?).ok()?;
        let bytes = literal.bytes.get(literal.offset..)?.get(..n)?;
        let mut unknown = Rc::clone(&literal.unknown);
        for (i, &byte) in bytes.iter().enumerate() {
            let pos = literal.offset + i;
            if unknown.contains(&pos) {
                continue;
            }
            let value = match incoming {
                Self::Zeroes => Some(0),
                Self::Literal(b) => b.byte(i as i64).map(i64::from),
                Self::Words { values, offset } => values.get(offset.checked_add(i as i64)?),
            };
            if value != Some(i64::from(byte)) {
                Rc::make_mut(&mut unknown).insert(pos);
                if unknown.len() > limit {
                    return None;
                }
            }
        }
        if Rc::ptr_eq(&unknown, &literal.unknown) {
            return Some(Self::Literal(Rc::clone(literal)));
        }
        Some(Self::Literal(Rc::new(KnownBytes {
            unknown,
            ..(**literal).clone()
        })))
    }

    fn from_words(common: Members, limit: usize) -> Option<Self> {
        // A loop can repeatedly shift a single edit across a huge buffer.
        // Bound the number of tracked positions by the function size.
        if common.values.len() > limit {
            return None;
        }
        if common.values.is_empty() {
            return (common.default == Some(0)).then_some(Self::Zeroes);
        }
        Some(Self::Words {
            values: Rc::new(common),
            offset: 0,
        })
    }

    fn store_element(contents: &mut Option<Self>, i: i64, value: Option<i64>, append: bool) {
        if let Some(Self::Literal(data)) = contents.as_mut() {
            if !data.is_text {
                let index = usize::try_from(i)
                    .ok()
                    .and_then(|i| data.offset.checked_add(i));
                if let Some(pos) = index
                    .filter(|&pos| pos < data.bytes.len() || (append && pos == data.bytes.len()))
                {
                    let byte = value.and_then(|n| u8::try_from(n).ok());
                    Rc::make_mut(data).store(pos, byte, append);
                    return;
                }
            }
        }
        Self::write_word(contents, i, value);
    }

    fn write_word(contents: &mut Option<Self>, i: i64, value: Option<i64>) {
        if matches!(contents, Some(Self::Zeroes)) && value == Some(0) {
            return;
        }
        // A single override never expands the initialized length.
        if !matches!(contents, Some(Self::Words { .. })) {
            let default = matches!(contents, Some(Self::Zeroes)).then_some(0);
            *contents = Some(Self::Words {
                values: Rc::new(Members {
                    default,
                    ..Members::default()
                }),
                offset: 0,
            });
        }
        let Some(Self::Words {values,offset}) = contents else {unreachable!()};
        if let Some(pos) = offset.checked_add(i) {
            Rc::make_mut(values).write(pos, value);
        } else {
            *contents = None;
        }
    }
}

// Mirror the go1.27.5 White_Space table, excluding U+180E. The host's
// Unicode classification can disagree with the compiled library.
fn white_space(c: char) -> bool {
    matches!(c as u32, 9..=13 | 32 | 133 | 160 | 5760 | 8192..=8202 |
        8232 | 8233 | 8239 | 8287 | 12288)
}

// No Unicode White_Space scalar needs more than three UTF-8 bytes.
// Test only complete edge characters. A malformed byte stops that edge.
fn trim_bounds(len: i64, byte: impl Fn(i64) -> Option<u8>) -> Option<(i64, i64)> {
    let mut lo = 0;
    let mut hi = len;
    for reverse in [false, true] {
        while lo < hi {
            let mut buf = [0; 3];
            let mut width = 0;
            for n in 1..=3.min(hi - lo) {
                let b = byte(if reverse { hi - n } else { lo + n - 1 })?;
                let chunk = if reverse {
                    buf[3 - n as usize] = b;
                    // Continue toward the start of a possible scalar.
                    if b & 0xc0 == 0x80 {
                        continue;
                    }
                    &buf[3 - n as usize..]
                } else {
                    buf[n as usize - 1] = b;
                    &buf[..n as usize]
                };
                match std::str::from_utf8(chunk) {
                    Err(e) if !reverse && e.error_len().is_none() => continue,
                    Ok(text) if text.chars().all(white_space) => width = n,
                    _ => {}
                }
                break;
            }
            if width == 0 {
                break;
            }
            if reverse {
                hi -= width;
            } else {
                lo += width;
            }
        }
    }
    Some((lo, hi))
}

// Keep only the original result and instruction. A chain of arithmetic
// has constant diagnostic cost regardless of its length.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResultOrigin {
    Call { instruction: usize, result: i64 },
    Ambiguous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Fact {
    Integer(i64),
    // Explicit Add/Done balance only. A captured handle or another
    // mutable call can change it and invalidates this local fact.
    WaitCount(i64),
    // -1 is exclusive, zero is free, positive values count read locks.
    LockMode(i64),
    PoolFactory(bool),
    NilCancel,
    // A condition created from a local exclusive lock shares its mode.
    CondOn(Slot),
    // A token represents aliases of a handle. Closure is permanent even
    // when other tasks change the queue. Readiness is never a static fact.
    Channel(Temp),
    ClosedChannel(Option<Span>),
    NilChannel,
    SequenceResult {
        value: i64,
        call: ResultOrigin,
    },
    // The value is a local integer plus a known signed offset.
    Scalar(Scalar),
    Aggregate(Rc<Members>),
    Map {
        keys: Rc<MapFacts>,
        // An independently owned clone can share the original count.
        source: Option<Slot>,
    },
    // An unknown length or capacity is still at least the length of that
    // same, unchanged buffer. Preserve the read site for diagnostics.
    End {
        owner: Slot,
        capacity: bool,
        offset: i64,
        // A stored integer survives even if its original buffer changes.
        saved: Option<Scalar>,
        at: Span,
    },
    Buffer {
        contents: Option<Contents>,
        // Relative to the loan's immediate parent, even with unknown bytes.
        start: Option<i64>,
        len: Option<i64>,
        cap: Option<i64>,
        source: Option<Extent>,
        cap_source: Option<Extent>,
        sizes: Sizes,
    },
}

impl Fact {
    fn shifted(&self, delta: i64) -> Option<Fact> {
        if let Some(n) = self.integer() {
            return n.checked_add(delta).map(Fact::Integer);
        }
        if let Fact::Scalar(value) = *self {
            return Some(Fact::Scalar(Scalar {
                slot: value.slot,
                offset: value.offset.checked_add(delta)?,
            }));
        }
        let Fact::End { owner, capacity, offset, saved, at } = *self else { return None };
        Some(Fact::End {
            owner,
            capacity,
            offset: offset.checked_add(delta)?,
            saved: saved.and_then(|value| {
                Some(Scalar {
                    slot: value.slot,
                    offset: value.offset.checked_add(delta)?,
                })
            }),
            at,
        })
    }

    fn sequence(value: i64, instruction: usize) -> Self {
        Self::SequenceResult {
            value,
            call: ResultOrigin::Call {
                instruction,
                result: value,
            },
        }
    }

    fn integer(&self) -> Option<i64> {
        match self {
            Self::Integer(n) | Self::SequenceResult { value: n, .. } => Some(*n),
            _ => None,
        }
    }

    fn buffer(len: Option<i64>, cap: Option<i64>) -> Self {
        Self::Buffer {
            start: None,
            contents: None,
            len,
            cap,
            source: None,
            cap_source: None,
            sizes: Sizes::default(),
        }
    }

    fn text(value: &str, at: Span) -> Self {
        Self::literal(value.as_bytes(), true, at)
    }

    fn literal(value: &[u8], is_text: bool, at: Span) -> Self {
        Self::Buffer {
            start: None,
            contents: Some(Contents::Literal(Rc::new(KnownBytes {
                bytes: Rc::new(value.to_vec()),
                unknown: Rc::default(),
                is_text,
                offset: 0,
                at,
            }))),
            len: Some(value.len() as i64),
            cap: (!is_text).then_some(value.len() as i64),
            source: None,
            cap_source: None,
            sizes: Sizes::default(),
        }
    }

    fn empty_map() -> Self {
        Self::Map {
            keys: Rc::new(MapFacts::empty()),
            source: None,
        }
    }

    fn scalar(&self) -> Option<Scalar> {
        match self {
            Self::Scalar(value) => Some(*value),
            Self::End { saved, .. } => *saved,
            _ => None,
        }
    }

    fn dependencies(&self) -> impl Iterator<Item = Slot> {
        let sources = match self {
            Self::Scalar(s) => [Some(s.slot), None, None, None],
            Self::Map { source, .. } => [*source, None, None, None],
            Self::End { owner, saved, .. } => [Some(*owner), saved.map(|s| s.slot), None, None],
            Self::Buffer {
                source,
                cap_source,
                sizes,
                ..
            } => [
                source.map(Extent::owner),
                cap_source.map(Extent::owner),
                sizes.length.map(|x| x.value.slot),
                sizes.capacity.map(|x| x.value.slot),
            ],
            _ => [None; 4],
        };
        sources.into_iter().flatten()
    }
}

type Locals = BTreeMap<Slot, Fact>;
type Temps = BTreeMap<Temp, Fact>;

#[derive(Default)]
struct State {
    locals: Locals,
    track_sizes: bool,
    // Avoid scanning every fact on stores to unrelated slots.
    extent_sources: BTreeSet<Slot>,
    // An operand evaluated before && or || can still be used after its join.
    temps: Temps,
}

fn reorders_elements(name: &str) -> bool {
    matches!(
        name,
        "slices.Sort" | "slices.SortFunc" | "slices.SortStableFunc" | "slices.Reverse"
    )
}

// Resolve scalar element references before inspecting buffer contents.
// Keep direct indices into a view relative to that descriptor. For
// alias checks root() would instead resolve the whole allocation.
fn element_place(f: &Function, mut p: Place, loans: &[Option<Loan>]) -> Place {
    while p.index.is_none() && f.locals[p.slot].ty.is_integer() {
        let Some(loan) = loans[p.slot] else { break };
        if f.ty(loan.owner) != f.locals[p.slot].ty {
            break;
        }
        p = loan.owner;
    }
    p
}

// Full views of a buffer share its bounds. Two strings in one record
// and a scanner's token and its reader can have unrelated lengths.
fn extent_owner(f: &Function, slot: Slot, loans: &[Option<Loan>]) -> Slot {
    let mut owner = Place::local(slot);
    while let Some(loan) = loans[owner.slot] {
        if loan.separate_storage || loan.bounds.is_some() {
            return owner.slot;
        }
        owner = Place {
            slot: loan.owner.slot,
            index: loan.owner.index.or(owner.index),
        };
    }
    if owner.index.is_none()
        && matches!(
            f.locals[owner.slot].ty,
            Ty::Buffer(_) | Ty::String | Ty::ByteBuffer | Ty::Map(_) | Ty::Owners(..)
        )
    {
        owner.slot
    } else {
        slot
    }
}

impl State {
    fn entry((locals, temps): (Locals, Temps), track_sizes: bool) -> Self {
        let extent_sources = locals
            .values()
            .chain(temps.values())
            .flat_map(Fact::dependencies)
            .collect();
        Self {
            locals,
            temps,
            track_sizes,
            extent_sources,
        }
    }

    fn forget_extent(&mut self, slot: Slot) {
        if self.extent_sources.remove(&slot) {
            // If another local holds the original integer, it can still
            // witness the equality after this assignment or mutable call.
            let saved = self
                .locals
                .iter()
                .filter_map(|(&s, fact)| {
                    let value = fact.scalar()?;
                    (s != slot && value.slot == slot).then_some(Scalar {
                        slot: s,
                        offset: value.offset,
                    })
                })
                .min_by_key(|value| value.offset);
            if let Some(copy) = saved {
                self.extent_sources.insert(copy.slot);
            }
            let keep = |fact: &mut Fact| {
                match fact {
                    Fact::Scalar(s) if s.slot == slot => {
                        let Some(copy) = s.rebase(saved) else { return false };
                        *s = copy;
                    }
                    Fact::End {
                        owner,
                        saved: scalar,
                        ..
                    } => {
                        if *owner == slot {
                            let Some(value) = *scalar else { return false };
                            *fact = Fact::Scalar(value);
                        } else if let Some(value) = *scalar {
                            if value.slot == slot {
                                *scalar = value.rebase(saved);
                            }
                        }
                    }
                    Fact::Map { source, .. } if *source == Some(slot) => {
                        *source = None;
                    }
                    Fact::Buffer {
                        sizes,
                        source,
                        cap_source,
                        ..
                    } => {
                        sizes.replace(slot, saved);
                        // Either bound can survive a change to the other source.
                        for origin in [source, cap_source] {
                            if origin.map(Extent::owner) == Some(slot) {
                                *origin = None;
                            }
                        }
                    }
                    _ => {}
                }
                true
            };

            self.locals.retain(|_, fact| keep(fact));
            self.temps.retain(|_, fact| keep(fact));
        }
    }

    fn fresh_channel(&mut self, t: Temp) {
        // A loop can create a new handle at the same instruction. Forget
        // previous aliases rather than conflating different iterations.
        self.locals.retain(|_, fact| *fact != Fact::Channel(t));
        self.temps.insert(t, Fact::Channel(t));
    }

    fn operand_fact(&self, x: Operand) -> Option<Fact> {
        match x {
            Operand::Nil => None,
            Operand::Literal(n) => Some(Fact::Integer(n)),
            Operand::Temp(t) => self.temps.get(&t).cloned(),
        }
    }

    fn number(&self, x: Operand) -> Option<i64> {
        match x {
            Operand::Nil => None,
            Operand::Literal(n) => Some(n),
            Operand::Temp(t) => self.temps.get(&t)?.integer(),
        }
    }

    fn arithmetic_source(&self, left: Operand, right: Operand) -> Option<ResultOrigin> {
        let source = |x| match x {
            Operand::Temp(t) => match self.temps.get(&t) {
                Some(Fact::SequenceResult { call, .. }) => Some(*call),
                _ => None,
            },
            _ => None,
        };
        match (source(left), source(right)) {
            (Some(a), Some(b)) if a != b => Some(ResultOrigin::Ambiguous),
            (a, b) => a.or(b),
        }
    }

    fn explain(&self, f: &Function, x: Operand, mut d: Diagnostic) -> Diagnostic {
        let Operand::Temp(t) = x else { return d };
        let Some(&Fact::SequenceResult { value, call }) = self.temps.get(&t) else { return d };
        let ResultOrigin::Call { instruction, result } = call else { return d };
        let inst = &f.code[instruction];
        let Action::Call(_, name, _) = &inst.op else { return d };
        let op = search::Operation::resolve(name);
        let comparison = name == "slices.Compare" || matches!(op, Some(search::Operation::Compare));
        let position = matches!(
            op,
            Some(search::Operation::Index | search::Operation::LastIndex)
        ) || ByteSearch::resolve(name).is_some()
            || matches!(name.as_str(), "slices.Index" | "slices.IndexFunc");
        let reason = if result == -1 && position {
            " because the search found no match"
        } else if result == 0 && comparison {
            " because the inputs compare equal"
        } else {
            ""
        };
        let displayed = if matches!(ByteOrder::reader(name),Some(order) if order.bytes==8) {
            (result as u64).to_string()
        } else {
            result.to_string()
        };
        let mut cause = format!("{name} returns {displayed}{reason}");
        if value != result {
            cause.push_str(&format!(
                ". The expression at the error evaluates to {value}"
            ));
        }
        if d.span == inst.at {
            d.message.push_str(&format!(" ({cause})"));
            d
        } else {
            d.note(inst.at, cause)
        }
    }

    fn buffer(&self, s: Slot) -> (Option<i64>, Option<i64>) {
        match self.locals.get(&s) {
            Some(Fact::Map { keys, .. }) if keys.exact => (Some(keys.minimum as i64), None),
            Some(Fact::Buffer { len, cap, .. }) => (*len, *cap),
            _ => (None, None),
        }
    }

    fn bound_fact(&self, owner: Slot, capacity: bool, at: Span) -> Fact {
        let (len, cap) = self.buffer(owner);
        if let Some(n) = if capacity { cap } else { len } {
            return Fact::Integer(n);
        }
        let sizes = self.sizes(owner);
        let size = if capacity {
            sizes.capacity
        } else {
            sizes.length
        };
        Fact::End {
            owner,
            capacity,
            offset: 0,
            saved: size.map(|arg| arg.value),
            at,
        }
    }

    // A count reaches the end of an input only if that input is no
    // longer than the other. A capacity can prove this even when spare
    // storage means the exact length is unknown.
    fn no_longer_than(&self, a: Slot, b: Slot) -> bool {
        let (_, cap) = self.buffer(a);
        if matches!((cap, self.buffer(b).0), (Some(c), Some(n)) if c <= n) {
            return true;
        }
        if self.invalid_end(a, b, false).is_some() {
            return true;
        }
        if let Extent::Offset {
            owner,
            capacity: false,
            offset,
        } = self.length_source(a)
        {
            if offset < 0 && self.length_source(owner) == self.length_source(b) {
                return true;
            }
        }
        false
    }

    fn copy_count(&self, dst: Slot, src: Slot, at: Span) -> Option<Fact> {
        match (self.buffer(dst).0, self.buffer(src).0) {
            (Some(d), Some(s)) => Some(Fact::Integer(d.min(s))),
            (Some(0), _) | (_, Some(0)) => Some(Fact::Integer(0)),
            _ if self.no_longer_than(dst, src) => Some(self.bound_fact(dst, false, at)),
            _ if self.no_longer_than(src, dst) => Some(self.bound_fact(src, false, at)),
            _ => None,
        }
    }

    fn length_source(&self, s: Slot) -> Extent {
        match self.locals.get(&s) {
            Some(Fact::Buffer {
                source: Some(origin),
                ..
            }) => *origin,
            Some(Fact::Map {
                source: Some(original),
                ..
            }) => Extent::Length(*original),
            _ => Extent::Length(s),
        }
    }

    fn capacity_source(&self, s: Slot) -> Extent {
        match self.locals.get(&s) {
            Some(Fact::Buffer {
                cap_source: Some(origin),
                ..
            }) => *origin,
            _ => Extent::Capacity(s),
        }
    }

    fn sizes(&self, s: Slot) -> Sizes {
        match self.locals.get(&s) {
            Some(Fact::Buffer { sizes, .. }) => *sizes,
            _ => Sizes::default(),
        }
    }

    // Keep signed offsets for comparing two sizes based on the same value.
    // Drop the relation if the accumulated offset cannot be represented.
    fn offset_by(&self, base: Operand, delta: i64) -> Option<Fact> {
        let Operand::Temp(t) = base else { return None };
        let fact = self.temps.get(&t)?;
        fact.shifted(delta)
    }

    fn bound_offset(&self, value: Operand) -> Option<(&'static str, i64, Span, Slot)> {
        let Operand::Temp(t) = value else { return None };
        let &Fact::End { owner, capacity, offset, at, .. } = self.temps.get(&t)? else { return None };
        Some((
            if capacity { "capacity" } else { "length" },
            offset,
            at,
            owner,
        ))
    }

    // Reads of an unknown length remain live only until a possible count
    // change. Multiple writes to a single key contribute at most one.
    fn map_minimum(&self, owner: Slot) -> i64 {
        self.map_keys(owner).map_or(0, |m| m.minimum as i64)
    }

    fn check_access(
        &self,
        at: Span,
        index: Operand,
        len: Option<i64>,
        cap: Option<i64>,
    ) -> Result<()> {
        check_index(at, self.number(index), len, cap)?;
        let Some((kind, limit)) = len.map(|n| ("length", n)).or_else(|| cap.map(|n| ("capacity", n))) else {
            return Ok(());
        };
        let Some((source, offset, read, owner)) = self.bound_offset(index) else { return Ok(()) };
        // The source may be unrelated to this target. Its size is nonnegative,
        // so adding at least the target limit either reaches it or wraps below zero.
        if offset >= limit {
            return Err(at
                .error("E104", format!("index adds {offset} to a nonnegative {source} and cannot fit within {kind} {limit}"))
                .note(read, format!("this {source} is at least zero"))
                .help("choose an index below the target length and check the source size first"));
        }
        let minimum = self.map_minimum(owner);
        let smallest = minimum.saturating_add(offset);
        if smallest >= limit {
            return Err(at
                .error(
                    "E104",
                    format!("index is at least {smallest}, out of bounds for {kind} {limit}"),
                )
                .note(read, format!("the map length here is at least {minimum}"))
                .help("choose a smaller index or increase the length of the indexed value"));
        }
        Ok(())
    }

    fn slice_length(&self, low: Operand, high: Operand) -> Option<i64> {
        if let (Some(start), Some(end)) = (self.number(low), self.number(high)) {
            return end.checked_sub(start);
        }
        if self.number(high) == Some(0) {
            return Some(0);
        }
        // Both endpoints must lie within a single live buffer. A common
        // base cancels regardless of its numeric value.
        let (Operand::Temp(lo), Operand::Temp(hi)) = (low, high) else { return None };
        let (lo, hi) = (self.temps.get(&lo)?, self.temps.get(&hi)?);
        if let (Some(a), Some(b)) = (lo.scalar(), hi.scalar()) {
            if a.slot == b.slot {
                return b.offset.checked_sub(a.offset);
            }
        }
        let end = |fact: &Fact| {
            let Fact::End { owner, capacity, offset, .. } = *fact else { return None };
            let base = if capacity {
                self.capacity_source(owner)
            } else {
                self.length_source(owner)
            };
            Some((base, offset))
        };
        let (a, start) = end(lo)?;
        let (b, stop) = end(hi)?;
        (a == b).then(|| stop.checked_sub(start))?
    }

    fn contents(&self, owner: Slot) -> Option<&Contents> {
        let Fact::Buffer { contents, .. } = self.locals.get(&owner)? else {return None};
        contents.as_ref()
    }

    fn contents_at(&self, owner: Slot, skip: Option<i64>) -> Option<Contents> {
        let text = match self.contents(owner)? {
            Contents::Zeroes => return Some(Contents::Zeroes),
            Contents::Words { values, offset } => {
                return Some(Contents::Words {
                    values: Rc::clone(values),
                    offset: offset.checked_add(skip?)?,
                })
            }
            Contents::Literal(text) => text,
        };
        let skip = skip?;
        if skip == 0 {
            return Some(Contents::Literal(Rc::clone(text)));
        }
        let offset = text.offset.checked_add(usize::try_from(skip).ok()?)?;
        (offset <= text.bytes.len()).then(|| {
            Contents::Literal(Rc::new(KnownBytes {
                offset,
                ..(**text).clone()
            }))
        })
    }

    fn dynamic_view(&self, owner: Slot, len: Option<i64>) -> Fact {
        let mut fact = Fact::buffer(len, None);
        if let Fact::Buffer { contents, .. } = &mut fact {
            *contents = self.contents_at(owner, None);
        }
        fact
    }

    // Both TrimSpace functions borrow their input and trim Unicode White_Space.
    // Reuse the actual view's byte interval, including a nonzero base offset.
    fn trimmed_bytes(&self, owner: Slot, at: Span) -> Option<Fact> {
        let len = self.buffer(owner).0.filter(|n| (0..=MAX_CAP).contains(n));
        let (low, high) = match (len, self.contents(owner)) {
            (_, Some(Contents::Zeroes)) => {
                return Some(self.returned_view(owner, ViewBounds::FULL, at));
            }
            (Some(0), _) => (0, 0),
            (Some(len), Some(Contents::Literal(text))) => trim_bounds(len, |i| text.byte(i))?,
            (Some(len), Some(Contents::Words { values, offset })) => {
                // Implicit zeros end the scan immediately. Unknown interior
                // positions do not matter once both edges are established.
                trim_bounds(len, |i| {
                    u8::try_from(values.get(offset.checked_add(i)?)?).ok()
                })?
            }
            _ => return None,
        };
        Some(self.slice_fact(owner, Operand::Literal(low), Operand::Literal(high), at))
    }

    fn check_boundary(&self, owner: Slot, index: i64, at: Span) -> Result<()> {
        if let Some(Contents::Literal(text)) = self.contents_at(owner, Some(index)) {
            if text.is_text && matches!(text.byte(0), Some(128..=191)) {
                return Err(at
                    .error(
                        "E104",
                        format!("string bound {index} splits a UTF-8 code point"),
                    )
                    .note(text.at, "the string literal is here")
                    .help("start and end a string slice at UTF-8 code point boundaries"));
            }
        }
        Ok(())
    }

    fn slice_fact(&self, owner: Slot, low: Operand, high: Operand, pos: Span) -> Fact {
        let len = self.slice_length(low, high);
        let Some(lo) = self.number(low) else { return self.dynamic_view(owner,len) };
        let cap = self.buffer(owner).1.and_then(|c| c.checked_sub(lo));
        let shift = |arg: SizeArgument| {
            let mut value = arg.value;
            value.offset = value.offset.checked_sub(lo)?;
            Some(SizeArgument {
                value,
                at: pos,
                origin: SizeOrigin::Slice,
            })
        };
        let source = match self.operand_fact(high) {
            Some(Fact::End {
                owner,
                capacity,
                offset,
                ..
            }) => offset.checked_sub(lo).map(|offset| {
                if offset != 0 {
                    Extent::Offset {
                        owner,
                        capacity,
                        offset,
                    }
                } else if capacity {
                    self.capacity_source(owner)
                } else {
                    self.length_source(owner)
                }
            }),
            _ => None,
        };
        Fact::Buffer {
            start: Some(lo),
            contents: self.contents_at(owner, Some(lo)),
            len,
            cap,
            source,
            cap_source: if lo == 0 {
                Some(self.capacity_source(owner))
            } else {
                lo.checked_neg().map(|offset| Extent::Offset {
                    owner,
                    capacity: true,
                    offset,
                })
            },
            sizes: Sizes {
                length: self.size_operand(high, pos).and_then(shift),
                capacity: self.sizes(owner).capacity.and_then(shift),
            },
        }
    }

    // On success the descriptor starts at low, has the requested
    // length and retains the remaining capacity of the input.
    fn window_fact(&self, owner: Slot, low: (Operand, Span), count: (Operand, Span)) -> Fact {
        let mut fact = self.suffix_fact(owner, low.0, low.1);
        if let Fact::Buffer {
            len, source, sizes, ..
        } = &mut fact
        {
            *len = self.number(count.0);
            *source = self.size_source(count.0);
            sizes.length = self.size_operand(count.0, count.1).map(|arg| SizeArgument {
                origin: SizeOrigin::Slice,
                ..arg
            });
        }
        fact
    }

    fn suffix_fact(&self, owner: Slot, low: Operand, at: Span) -> Fact {
        if let Some(skip) = self.number(low).filter(|&n| n >= 0) {
            return self.returned_view(owner, ViewBounds::suffix(skip), at);
        }
        // An expression such as len(a)-2 determines the length of a
        // successful suffix without revealing the size of the allocation.
        let len = match self.operand_fact(low) {
            Some(Fact::End {
                owner: src,
                capacity: false,
                offset,
                ..
            }) if offset <= 0 && self.length_source(owner) == self.length_source(src) => {
                offset.checked_neg()
            }
            _ => None,
        };
        self.dynamic_view(owner, len)
    }

    fn returned_view(&self, owner: Slot, bounds: ViewBounds, at: Span) -> Fact {
        use view_bounds::Length::*;
        let (len, cap) = self.buffer(owner);
        let skip = bounds.skip(len);
        let (len, reduction) = match bounds.length {
            Some(Fixed(n)) => (Some(n), None),
            Some(ShorterBy(n)) => (len.and_then(|size| size.checked_sub(n)), Some(n)),
            None => (None, None),
        };
        let cap = cap
            .zip(skip)
            .and_then(|(size, skip)| size.checked_sub(skip));
        let origin = |amount, capacity| match amount {
            0 if capacity => self.capacity_source(owner),
            0 => self.length_source(owner),
            n => Extent::Offset {
                owner,
                capacity,
                offset: -n,
            },
        };
        let size = |(arg, n): (SizeArgument, i64)| {
            let mut value = arg.value;
            value.offset = value.offset.checked_sub(n)?;
            Some(SizeArgument {
                value,
                at,
                origin: SizeOrigin::Slice,
            })
        };
        let sizes = self.sizes(owner);
        Fact::Buffer {
            start: skip,
            contents: self.contents_at(owner, skip),
            len,
            cap,
            source: reduction.map(|n| origin(n, false)),
            cap_source: skip.map(|n| origin(n, true)),
            sizes: Sizes {
                length: sizes.length.zip(reduction).and_then(size),
                capacity: sizes.capacity.zip(skip).and_then(size),
            },
        }
    }

    fn check_slice(
        &self,
        f: &Function,
        owner: Slot,
        lower: (Operand, Span),
        upper: Option<(Operand, Span)>,
    ) -> Result<()> {
        let (low, start) = lower;
        let (len, cap) = self.buffer(owner);
        let limit = len.or(cap).unwrap_or(MAX_CAP);
        let help = "use bounds satisfying 0 <= low <= high <= len(buffer)";
        for (which, endpoint) in [("lower", Some(lower)), ("upper", upper)] {
            let Some((value, at)) = endpoint else { continue };
            if let Some(n) = self.number(value) {
                if n < 0 || n > limit {
                    let error = at
                        .error(
                            "E104",
                            format!("slice {which} bound {n} is outside 0..={limit}"),
                        )
                        .help(help);
                    return Err(self.explain(f, value, error));
                }
                self.check_boundary(owner, n, at)
                    .map_err(|d| self.explain(f, value, d))?;
            }
            if let Some((_, offset, read, source)) = self.bound_offset(value) {
                let reaches_end = match self.operand_fact(value) {
                    Some(Fact::End { capacity, .. }) => {
                        self.invalid_end(owner, source, capacity).is_some()
                    }
                    _ => false,
                };
                if (offset > 0 && reaches_end)
                    || self.map_minimum(source).saturating_add(offset) > limit
                {
                    return Err(at
                        .error(
                            "E104",
                            format!("slice {which} bound cannot fit within the buffer length"),
                        )
                        .note(read, "the bound is based on this length or capacity")
                        .help(help));
                }
            }
        }
        let Some((high, end)) = upper else { return Ok(()) };
        if matches!((self.number(low), self.number(high)), (Some(a), Some(b)) if a > b)
            || self.excess_length(low, high).is_some()
        {
            let error = start
                .error("E104", "slice lower bound exceeds the upper bound")
                .note(end, "this is the exclusive upper bound")
                .help(help);
            let error = self.explain(f, low, error);
            return Err(self.explain(f, high, error));
        }
        Ok(())
    }

    fn check_window(
        &self,
        f: &Function,
        owner: Slot,
        low: (Operand, Span),
        count: (Operand, Span),
    ) -> Result<()> {
        self.check_slice(f, owner, low, None)?;
        let (len, cap) = self.buffer(owner);
        let limit = len.or(cap).unwrap_or(MAX_CAP);
        let start = self.number(low.0).unwrap_or(0);
        let help = "use a nonnegative size no larger than the remaining length";
        if let Some(size) = self.number(count.0) {
            // A valid start is nonnegative. Subtracting it from the
            // available length avoids overflowing a signed endpoint.
            if size < 0 || size > limit - start {
                let error = count
                    .1
                    .error(
                        "E104",
                        format!(
                            "slice size {size} is outside 0..={} for this input",
                            limit - start
                        ),
                    )
                    .note(low.1, "this argument selects the start of the slice")
                    .help(help);
                return Err(self.explain(f, count.0, error));
            }
            if self.number(low.0).is_some() {
                self.check_boundary(owner, start + size, count.1)
                    .map_err(|d| self.explain(f, count.0, d))?;
            }
        }
        for (value, extra) in [(count, self.number(low.0)), (low, self.number(count.0))] {
            if let Some(Fact::End {
                owner: source,
                capacity,
                offset,
                at,
                ..
            }) = self.operand_fact(value.0)
            {
                let minimum = offset.saturating_add(extra.unwrap_or(0));
                if minimum > limit
                    || (minimum > 0 && self.invalid_end(owner, source, capacity).is_some())
                {
                    return Err(value
                        .1
                        .error("E104", "slice start plus size exceeds the input length")
                        .note(
                            at,
                            "this bound leaves too few elements for the requested interval",
                        )
                        .help(help));
                }
            }
        }
        Ok(())
    }

    fn check_size_offset(
        &self,
        at: Span,
        dimension: &str,
        value: Operand,
        limit: i64,
    ) -> Result<()> {
        let Some((bound, offset, read, owner)) = self.bound_offset(value) else { return Ok(()) };
        // Only live lengths and capacities are known to be nonnegative.
        // A plain integer may be negative and cancel a positive offset.
        if offset > limit {
            return Err(at.error(
                "E105",
                format!("buffer {dimension} cannot fit within {limit} elements after adding {offset} to a nonnegative {bound}"),
            )
            .note(read, format!("this {bound} is at least zero"))
            .help("reduce the offset or check the requested dimensions before allocation"));
        }
        let minimum = self.map_minimum(owner);
        let smallest = minimum.saturating_add(offset);
        if smallest > limit {
            return Err(at
                .error("E105", format!("buffer {dimension} is at least {smallest}, exceeding the limit of {limit} elements"))
                .note(read, format!("the map length here is at least {minimum}"))
                .help("reduce the requested length or increase the available capacity"));
        }
        Ok(())
    }

    // A valid capacity is nonnegative. Adding a strictly positive difference
    // either exceeds that capacity or wraps to a negative length. Unknown
    // integer bases can be compared only when they still denote one value.
    fn excess_length(&self, len: Operand, cap: Operand) -> Option<i64> {
        let (Operand::Temp(n), Operand::Temp(c)) = (len, cap) else { return None };
        let (n, c) = (self.temps.get(&n)?, self.temps.get(&c)?);
        if let (Some(a), Some(b)) = (n.scalar(), c.scalar()) {
            if let Some(delta) = a.excess(b) {
                return Some(delta);
            }
        }
        let bound = |fact: &Fact| match *fact {
            Fact::End {
                owner,
                capacity,
                offset,
                ..
            } => {
                let source = if capacity {
                    self.capacity_source(owner)
                } else {
                    self.length_source(owner)
                };
                Some((owner, capacity, source, offset))
            }
            _ => None,
        };
        let (owner, _, a, x) = bound(n)?;
        let (_, capacity, b, y) = bound(c)?;
        // A buffer's capacity also bounds the length of a same-length clone.
        let at_least = a == b || (!capacity && self.length_source(owner) == b);
        x.checked_sub(y).filter(|delta| at_least && *delta > 0)
    }

    fn size_operand(&self, x: Operand, at: Span) -> Option<SizeArgument> {
        let Operand::Temp(t) = x else { return None };
        let value = self.temps.get(&t)?.scalar()?;
        Some(SizeArgument {
            value,
            at,
            origin: SizeOrigin::Make,
        })
    }

    fn size_source(&self, size: Operand) -> Option<Extent> {
        let Operand::Temp(t) = size else { return None };
        let Fact::End { owner, capacity, offset, .. } = *self.temps.get(&t)? else { return None };
        Some(if offset != 0 {
            Extent::Offset {
                owner,
                capacity,
                offset,
            }
        } else if capacity {
            self.capacity_source(owner)
        } else {
            self.length_source(owner)
        })
    }

    // The cursor can take several values at the loop header. A guarded
    // element load still yields a constant if every possible value agrees.
    fn uniform_element(&self, f: &Function, slot: Slot, loans: &[Option<Loan>]) -> Option<i64> {
        match f.locals[slot].ty {
            Ty::Array(n, _) => {
                let owner = root(Place::local(slot), loans);
                let Fact::Aggregate(values) = self.locals.get(&owner.slot)? else {return None};
                values.uniform(0, n as i64)
            }
            Ty::Buffer(_) => {
                let owner = extent_owner(f, slot, loans);
                let (len, cap) = self.buffer(owner);
                if len == Some(0) || cap == Some(0) {
                    return None;
                }
                match self.contents(owner)? {
                    Contents::Zeroes => Some(0),
                    Contents::Words { values, offset } => values.uniform(*offset, len?),
                    Contents::Literal(data) => {
                        let bytes = data.interval(len?)?;
                        let (&first, rest) = bytes.split_first()?;
                        rest.iter().all(|&b| b == first).then_some(i64::from(first))
                    }
                }
            }
            _ => None,
        }
    }

    fn load(&self, f: &Function, mut p: Place, loans: &[Option<Loan>]) -> Option<Fact> {
        p = element_place(f, p, loans);
        if matches!(f.locals[p.slot].ty, Ty::String | Ty::Buffer(_)) {
            if let Some(index) = p.index {
                let owner = extent_owner(f, p.slot, loans);
                // Bounds validation precedes this load. Every successful
                // read of a fresh integer or byte allocation yields zero.
                if matches!(self.contents(owner), Some(Contents::Zeroes)) {
                    return Some(Fact::Integer(0));
                }
                let n = self.number(index)?;
                if let Some(Contents::Words { values, offset }) = self.contents(owner) {
                    return values.get(offset.checked_add(n)?).map(Fact::Integer);
                }
                if !(0..self.buffer(owner).0?).contains(&n) {
                    return None;
                }
                let Contents::Literal(data) = self.contents(owner)? else {return None};
                let byte = data.byte(n)?;
                return Some(Fact::Integer(i64::from(byte)));
            }
        }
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
        let Some(index) = p.index else {
            return self.locals.get(&p.slot).cloned().or_else(|| {
                (self.track_sizes && f.locals[p.slot].ty.is_integer()).then_some(Fact::Scalar(Scalar { slot: p.slot, offset: 0 }))
            });
        };
        let Fact::Aggregate(members) = self.locals.get(&p.slot)? else { return None };
        if !f.ty(p).is_integer() {
            return None;
        }
        members.get(self.number(index)?).map(Fact::Integer)
    }

    // Each map has one key type. Canonicalize exactly like the native
    // lookup, including signed zero. Never infer equality for NaN.
    fn known_key(
        &self,
        f: &Function,
        s: Slot,
        key: &MapKey,
        loans: &[Option<Loan>],
    ) -> Option<String> {
        let fact = match key {
            MapKey::Literal(text) => return Some(text.clone()),
            MapKey::Scalar(x) => {
                let bits = self.number(*x)?;
                let Ty::Map(m)=f.locals[s].ty else{unreachable!()};
                if let crate::maps::Key::Real(k) = m.key {
                    let value = k.decode(bits);
                    if value.is_nan() {
                        return None;
                    }
                    if value == 0.0 {
                        return Some("0".into());
                    }
                }
                return Some(bits.to_string());
            }
            MapKey::Read(p) if p.index.is_none() => {
                self.locals.get(&extent_owner(f, p.slot, loans))?.clone()
            }
            MapKey::Read(_) => return None,
            MapKey::Transfer(x) => self.operand_fact(*x)?,
        };
        let Fact::Buffer{len:Some(n),contents,..}=fact else{return None};
        if n == 0 {
            return Some(String::new());
        }
        let Contents::Literal(data)=contents? else{return None};
        std::str::from_utf8(data.interval(n)?)
            .ok()
            .map(str::to_owned)
    }

    fn update_key(&mut self, owner: Slot, key: Option<&str>, entry: Entry) {
        let Some(key)=key else{
            self.forget_map_length(owner);
            self.locals.remove(&owner);
            return;
        };
        let old = self.map_keys(owner).and_then(|map| map.get(key));
        if !matches!(
            (old, entry),
            (Some(Entry::Present(_)), Entry::Present(_)) | (Some(Entry::Missing), Entry::Missing)
        ) {
            self.forget_map_length(owner);
        }
        self.map_mut(owner).set(key, entry);
    }

    fn map_keys(&self, owner: Slot) -> Option<&MapFacts> {
        match self.locals.get(&owner)? {
            Fact::Map { keys, .. } => Some(keys),
            _ => None,
        }
    }

    // Invalidate both reads of this map's old length and the link from
    // a modified snapshot to its original. The key facts remain useful.
    fn forget_map_length(&mut self, owner: Slot) {
        self.forget_extent(owner);
        if let Some(Fact::Map { source, .. }) = self.locals.get_mut(&owner) {
            *source = None;
        }
    }

    fn map_mut(&mut self, owner: Slot) -> &mut MapFacts {
        let fact = self.locals.entry(owner).or_insert_with(|| Fact::Map {
            keys: Rc::default(),
            source: None,
        });
        let Fact::Map { keys, .. } = fact else { unreachable!() };
        Rc::make_mut(keys)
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

    // Keep one sparse snapshot per independent value. A mutable view
    // writes the same element in each parent, with a relative offset.
    fn store_word(
        &mut self,
        f: &Function,
        slot: Slot,
        index: Option<i64>,
        value: Option<i64>,
        loans: &[Option<Loan>],
    ) {
        self.update_words(f, slot, index, loans, |contents, _, i| {
            Contents::store_element(contents, i, value, false);
        });
    }

    fn update_words(
        &mut self,
        f: &Function,
        slot: Slot,
        mut index: Option<i64>,
        loans: &[Option<Loan>],
        update: impl Fn(&mut Option<Contents>, Option<i64>, i64),
    ) {
        let mut current = extent_owner(f, slot, loans);
        loop {
            let Some(i) = index.filter(|i| (0..MAX_CAP).contains(i)) else {
                self.forget_contents(current, loans);
                return;
            };
            let fact = self
                .locals
                .entry(current)
                .or_insert_with(|| Fact::buffer(None, None));
            let Fact::Buffer {contents, start, len, ..} = fact else {return};
            update(contents, *len, i);
            let Some(loan) = loans[current] else {return};
            if loan.bounds.is_none() || loan.owner.index.is_some() {
                return;
            }
            index = start.and_then(|skip| skip.checked_add(i));
            current = extent_owner(f, loan.owner.slot, loans);
        }
    }

    fn forget_contents(&mut self, mut slot: Slot, loans: &[Option<Loan>]) {
        // A write through a child also changes every containing view.
        // Other aliases cannot be live across this exclusive access.
        loop {
            if let Some(Fact::Buffer { contents, .. }) = self.locals.get_mut(&slot) {
                *contents = None;
            }
            let Some(loan) = loans[slot] else { break };
            slot = loan.owner.slot;
        }
    }

    // A move invalidates references to the old owner. A saved integer can
    // still express its length independently, including a saved len(x) + k.
    fn remember_length(&mut self, slot: Slot) {
        if !self.track_sizes
            || !self.extent_sources.contains(&slot)
            || self.sizes(slot).length.is_some()
            || self.buffer(slot).0.is_some()
        {
            return;
        }
        let length = self.locals.values().find_map(|fact| {
            let Fact::End { owner, capacity: false, offset, saved: Some(value), at } = *fact else {
                return None;
            };
            if owner != slot {
                return None;
            }
            Some(SizeArgument {
                value: Scalar {
                    slot: value.slot,
                    offset: value.offset.checked_sub(offset)?,
                },
                at,
                origin: SizeOrigin::SavedLength,
            })
        });
        if let Some(length) = length {
            let buffer = self
                .locals
                .entry(slot)
                .or_insert_with(|| Fact::buffer(None, None));
            if let Fact::Buffer { sizes, .. } = buffer {
                sizes.length = Some(length);
            }
        }
    }

    fn append_elements(
        &mut self,
        src: Temp,
        at: Span,
        values: impl IntoIterator<Item = Option<i64>>,
    ) -> Option<Fact> {
        // Move the consumed owner's sparse entries once. Model each element in
        // turn because one word can cross several growth boundaries.
        let Fact::Buffer { mut len, mut cap, mut contents, sizes, .. } = self.temps.remove(&src)? else { return None };
        let mut length = sizes.length;
        for value in values {
            length = length.and_then(|arg| {
                let mut value = arg.value;
                value.offset = value.offset.checked_add(1)?;
                Some(SizeArgument {
                    value,
                    at,
                    origin: SizeOrigin::Append,
                })
            });
            cap = match (len, cap) {
                (Some(n), Some(c)) if n == c => c.checked_mul(2).and_then(|x| x.checked_add(1)),
                (Some(_), c) => c,
                _ => None,
            };
            if let Some(n) = len.filter(|n| (0..MAX_CAP).contains(n)) {
                if n == 0 && !matches!(contents, Some(Contents::Literal(_))) {
                    contents = Some(Contents::Zeroes);
                }
                // A snapshot can start in the middle of another buffer.
                // Overwrite the new slot even for an unknown value.
                Contents::store_element(&mut contents, n, value, true);
            } else if value != Some(0) || !matches!(contents, Some(Contents::Zeroes)) {
                contents = None;
            }
            len = len.and_then(|n| n.checked_add(1));
        }
        let mut result = Fact::buffer(len, cap);
        let Fact::Buffer { contents: destination, sizes, .. } = &mut result else { unreachable!() };
        *destination = contents;
        // Capacity may have changed independently of the length.
        sizes.length = length;
        Some(result)
    }

    fn save_result(&mut self, t: Temp, result: Fact, instruction: usize) {
        let fact = match result {
            Fact::Integer(value) => Fact::sequence(value, instruction),
            other => other,
        };
        self.extent_sources.extend(fact.dependencies());
        self.temps.insert(t, fact);
    }

    // A local lock's mode is known only until a helper, interface or
    // retained reference can change it. Never infer a TryLock result.
    fn lock_step(
        &self,
        name: &str,
        args: &[Argument],
        loans: &[Option<Loan>],
        at: Span,
    ) -> Result<Option<(Slot, i64)>> {
        let [Argument::Borrow(p,true,_)] = args else { return Ok(None) };
        let slot = root(*p, loans).slot;
        let (slot, name) = match self.locals.get(&slot) {
            Some(Fact::CondOn(lock)) => (
                *lock,
                match name {
                    "sync.condLocker.Lock" => "sync.Mutex.Lock",
                    "sync.condLocker.Unlock" => "sync.Mutex.Unlock",
                    _ => name,
                },
            ),
            _ => (slot, name),
        };
        let Some(Fact::LockMode(mode)) = self.locals.get(&slot) else { return Ok(None) };
        let next = match name {
            "sync.Cond.Wait" if *mode == -1 => -1,
            "sync.Cond.Wait" => {
                return Err(at
                    .error("E210", "sync.Cond.Wait requires its associated lock")
                    .help("acquire the condition's L lock before calling Wait"))
            }
            "sync.Mutex.Lock" | "sync.RWMutex.Lock" if *mode == 0 => -1,
            "sync.Mutex.Unlock" | "sync.RWMutex.Unlock" if *mode == -1 => 0,
            "sync.RWMutex.RLock" if *mode >= 0 => mode + 1,
            "sync.RWMutex.RUnlock" if *mode > 0 => mode - 1,
            "sync.Mutex.Lock" | "sync.RWMutex.Lock" | "sync.RWMutex.RLock" => {
                return Err(at
                    .error(
                        "E210",
                        format!("{name} would block on a lock held by this task"),
                    )
                    .help("release the held lock before taking another lock mode"));
            }
            "sync.Mutex.Unlock" | "sync.RWMutex.Unlock" | "sync.RWMutex.RUnlock" => {
                let required = if name.ends_with(".RUnlock") {
                    "read"
                } else {
                    "exclusive"
                };
                return Err(at
                    .error("E210", format!("{name} requires a held {required} lock"))
                    .help("match Unlock with Lock and RUnlock with RLock"));
            }
            _ => return Ok(None),
        };
        Ok(Some((slot, next)))
    }

    fn wait_delta(
        &self,
        name: &str,
        args: &[Argument],
        loans: &[Option<Loan>],
    ) -> Option<(Slot, i64)> {
        let [Argument::Borrow(p, true, _), rest @ ..] = args else { return None };
        let delta = match (name, rest) {
            ("sync.WaitGroup.Add", [Argument::Value(x, _, _)]) => self.number(*x)?,
            ("sync.WaitGroup.Done", []) => -1,
            _ => return None,
        };
        Some((root(*p, loans).slot, delta))
    }

    fn apply(
        &mut self,
        f: &Function,
        i: usize,
        loans: &[Option<Loan>],
        results: &view_bounds::Results,
    ) {
        use Fact::{Buffer, Channel, ClosedChannel, Integer, NilChannel};
        let inst = &f.code[i];
        if let Action::Call(out, name, args) = &inst.op {
            // A private pool keeps its factory across Get and Put. A
            // mutable helper or a worker invalidates the fact below.
            if let Some(Argument::Borrow(p, true, _)) = args.first() {
                if matches!(
                    name.as_str(),
                    "sync.poolSet" | "sync.poolClear" | "sync.Pool.Get" | "sync.Pool.Put"
                ) {
                    let slot = root(*p, loans).slot;
                    if let Some(Fact::PoolFactory(bound)) = self.locals.get_mut(&slot) {
                        match name.as_str() {
                            "sync.poolSet" => *bound = true,
                            "sync.poolClear" => *bound = false,
                            _ => (),
                        }
                    }
                    return;
                }
            }
            if name == "sync.NewCond" {
                if let ([(t, Ty::Cond)], [Argument::Borrow(p, true, _)]) =
                    (out.as_slice(), args.as_slice())
                {
                    let lock = root(*p, loans).slot;
                    self.temps.insert(*t, Fact::CondOn(lock));
                    return;
                }
            }
            if let Some((slot, delta)) = self.wait_delta(name, args, loans) {
                if let Some(Fact::WaitCount(n)) = self.locals.get_mut(&slot) {
                    *n = n.saturating_add(delta);
                }
                return;
            }
            if let Ok(Some((slot, mode))) = self.lock_step(name, args, loans, inst.at) {
                self.locals.insert(slot, Fact::LockMode(mode));
                return;
            }
            if name == "sync.begin" {
                // The compiler-owned worker ticket uses a separate count.
                return;
            }
            if self.byte_buffer(f, loans, i, name, args, out)
                || self.cut(f, loans, i, name, args, out)
                || self.varint(f, loans, i, name, args, out)
            {
                return;
            }
            if let [(t, Ty::Buffer(Element::Int))] = out.as_slice() {
                if let Ok(Some(fact)) = self.slice_edit(name, args, f, loans, inst.at) {
                    self.save_result(*t, fact, i);
                    return;
                }
            }
            if let ([(t, Ty::INT)], [Argument::Value(x, Ty::INT, _)]) =
                (out.as_slice(), args.as_slice())
            {
                if let Some(n) = self.number(*x).filter(|n| (0..=MAX_CAP).contains(n)) {
                    let bound =
                        match name.as_str() {
                            "ascii85.MaxEncodedLen" => Some((n + 3) / 4 * 5),
                            "hex.EncodedLen" => Some(n * 2),
                            "hex.DecodedLen" => Some(n / 2),
                            "base32.StdEncoding.EncodedLen" | "base32.HexEncoding.EncodedLen" => {
                                Some((n + 4) / 5 * 8)
                            }
                            "base32.StdEncoding.DecodedLen" | "base32.HexEncoding.DecodedLen" => {
                                Some(n / 8 * 5)
                            }
                            "base64.StdEncoding.EncodedLen" | "base64.URLEncoding.EncodedLen" => {
                                Some((n + 2) / 3 * 4)
                            }
                            "base64.StdEncoding.DecodedLen" | "base64.URLEncoding.DecodedLen" => {
                                Some(n / 4 * 3)
                            }
                            "base64.RawStdEncoding.EncodedLen"
                            | "base64.RawURLEncoding.EncodedLen" => Some((n * 4 + 2) / 3),
                            "base64.RawStdEncoding.DecodedLen"
                            | "base64.RawURLEncoding.DecodedLen" => Some(n * 3 / 4),
                            _ => None,
                        };
                    if let Some(bytes) = bound {
                        self.save_result(*t, Integer(bytes), i);
                        return;
                    }
                }
            }
            if let [(t, ty @ (Ty::String | Ty::Buffer(Element::Byte)))] = out.as_slice() {
                if let Some(size) = self.transform_size(name, args, inst.at, f, loans) {
                    if (0..=i128::from(MAX_CAP)).contains(&size) {
                        let len = size as i64;
                        self.save_result(
                            *t,
                            Fact::buffer(Some(len), (*ty != Ty::String).then_some(len)),
                            i,
                        );
                    }
                    return;
                }
            }
            if matches!(name.as_str(), "internal.copyInt" | "internal.copyByte") {
                let [(t, _)] = out.as_slice() else { unreachable!() };
                let [Argument::Borrow(dst, true, _), source] = args.as_slice() else { unreachable!() };
                let dst = extent_owner(f, dst.slot, loans);
                if let Some(fact) = self.copy_elements(dst, source, inst.at, f, loans) {
                    self.extent_sources.extend(fact.dependencies());
                    self.temps.insert(*t, fact);
                }
                return;
            }
            if let (
                Some(order),
                [(t, Ty::Buffer(Element::Byte))],
                [Argument::Value(Operand::Temp(src), _, _), Argument::Value(x, Ty::Number(_), _)],
            ) = (ByteOrder::appender(name), out.as_slice(), args.as_slice())
            {
                let word = self.number(*x);
                let values = (0..order.bytes).map(|i| order.encode(word, i));
                if let Some(fact) = self.append_elements(*src, inst.at, values) {
                    self.save_result(*t, fact, i);
                }
                return;
            }
            if let (
                Some(order),
                [Argument::Borrow(dst, true, _), Argument::Value(x, Ty::Number(_), _)],
            ) = (ByteOrder::writer(name), args.as_slice())
            {
                let word = self.number(*x);
                for i in 0..order.bytes {
                    self.store_word(f, dst.slot, Some(i), order.encode(word, i), loans);
                }
                return;
            }
            for arg in args {
                if let Argument::Borrow(p, true, _) = arg {
                    let p = element_place(f, *p, loans);
                    if let (Some(index), Ty::Buffer(Element::Int)) = (p.index, f.locals[p.slot].ty)
                    {
                        // An exclusive scalar parameter cannot reach adjacent
                        // elements or replace its containing descriptor.
                        self.store_word(f, p.slot, self.number(index), None, loans);
                    } else if matches!(f.locals[p.slot].ty, Ty::Buffer(_)) {
                        let owner = extent_owner(f, p.slot, loans);
                        if reorders_elements(name) {
                            if matches!(self.contents(owner), Some(Contents::Zeroes)) {
                                continue;
                            }
                            if let Some(count) = self.buffer(owner).0 {
                                self.reorder_elements(f, owner, count, name, loans);
                                continue;
                            }
                        }

                        self.forget_contents(p.slot, loans);
                    }
                }
            }
            if let (Some(order), [(t, Ty::Number(_))], [Argument::Borrow(p, false, _)]) =
                (ByteOrder::reader(name), out.as_slice(), args.as_slice())
            {
                let slot = extent_owner(f, p.slot, loans);
                if matches!(self.buffer(slot).0, Some(n) if n >= order.bytes) {
                    if let Some(word) = self.contents(slot).and_then(|c| order.decode(c)) {
                        self.save_result(*t, Integer(word), i);
                    }
                }
                return;
            }
            if name == "slices.BinarySearch" {
                let [(t, Ty::INT), (ok, Ty::Bool)] = out.as_slice() else {return};
                if let Some((index, found)) = self.insertion_position(args, inst.at, f, loans) {
                    self.save_result(*t, index, i);
                    if let Some(flag) = found {
                        self.temps.insert(*ok, Integer(i64::from(flag)));
                    }
                }
                return;
            }
            if let [(t, Ty::INT)] = out.as_slice() {
                if let Some(fact) = self.sequence_result(name, args, inst.at, f, loans) {
                    self.save_result(*t, fact, i);
                    return;
                }
            }

            if matches!(name.as_str(), "strings.TrimSpace" | "bytes.TrimSpace") {
                if let ([(t, Ty::View(_))], [Argument::Borrow(p, false, _)]) =
                    (out.as_slice(), args.as_slice())
                {
                    let owner = extent_owner(f, p.slot, loans);
                    if let Some(fact) = self.trimmed_bytes(owner, inst.at) {
                        self.extent_sources.extend(fact.dependencies());
                        self.temps.insert(*t, fact);
                    }
                }
                return;
            }
            if let Some(range) = results.get(name).and_then(|b| b.interval(args, inst.at)) {
                if let [(t, Ty::View(_))] = out.as_slice() {
                    let owner = extent_owner(f, range.owner, loans);
                    let fact = match range.high {
                        Upper::Index((end, pos)) => self.slice_fact(owner, range.low.0, end, pos),
                        Upper::End => self.suffix_fact(owner, range.low.0, range.low.1),
                        Upper::Count(count) => self.window_fact(owner, range.low, count),
                    };
                    self.extent_sources.extend(fact.dependencies());
                    self.temps.insert(*t, fact);
                }
                return;
            }
        }
        let (t, fact) = match inst.op {
            Action::Embedded(s, ref files) => {
                let ty = f.locals[s].ty;
                if matches!(ty, Ty::Buffer(_) | Ty::String) {
                    let size = files.0[0].1.len() as i64;
                    self.locals.insert(
                        s,
                        Fact::buffer(Some(size), (ty != Ty::String).then_some(size)),
                    );
                }
                return;
            }
            Action::Interface(_, source, _) => {
                let owner = root(source, loans).slot;
                if matches!(
                    self.locals.get(&owner),
                    Some(Fact::LockMode(_) | Fact::WaitCount(_))
                ) {
                    self.locals.remove(&owner);
                }
                return;
            }
            Action::Bind(s, source, descriptor) => {
                // A loop can bind a fresh token, field or subrange to the same slot.
                self.forget_extent(s);
                self.locals.remove(&s);
                if let Some(t) = descriptor {
                    if let Some(fact @ Buffer { .. }) = self.temps.get(&t) {
                        self.locals.insert(s, fact.clone());
                    } else if let Some(bounds) = loans[s].and_then(|loan| loan.bounds) {
                        let owner = extent_owner(f, source.slot, loans);
                        let fact = self.returned_view(owner, bounds, inst.at);
                        self.extent_sources.extend(fact.dependencies());
                        self.locals.insert(s, fact);
                    }
                }
                return;
            }
            Action::Slice(t, slot, (low, _), (high, pos)) => {
                let owner = extent_owner(f, slot, loans);
                (t, Some(self.slice_fact(owner, low, high, pos)))
            }
            Action::Zero(s) => {
                self.forget_extent(s);
                let fact = match f.locals[s].ty {
                    Ty::Number(_) | Ty::Float(_) | Ty::Bool => Integer(0),
                    ty if byte_buffer::is_builder(f, ty) => Fact::buffer(Some(0), Some(0)),
                    Ty::Array(..) | Ty::Record(..) | Ty::OwnedRecord(..) => {
                        Fact::Aggregate(Rc::new(Members {
                            default: Some(0),
                            ..Members::default()
                        }))
                    }
                    Ty::WaitGroup => Fact::WaitCount(0),
                    Ty::SyncPool => Fact::PoolFactory(false),
                    Ty::Cancel | Ty::CancelCause => Fact::NilCancel,
                    Ty::Mutex | Ty::RwMutex => {
                        // The same declaration can start a fresh lock on
                        // each iteration while a prior condition survives.
                        self.locals
                            .retain(|_, fact| !matches!(fact,Fact::CondOn(lock) if *lock==s));
                        Fact::LockMode(0)
                    }
                    Ty::Channel(_) => NilChannel,
                    Ty::Map(_) => Fact::empty_map(),
                    Ty::Owners(..) | Ty::Buffer(_) | Ty::ByteBuffer | Ty::String => {
                        Fact::buffer(Some(0), Some(0))
                    }
                    _ => return,
                };
                self.locals.insert(s, fact);
                return;
            }
            Action::MakeChannel(t, ..) => {
                self.fresh_channel(t);
                return;
            }
            Action::Load(t, p) if matches!(f.ty(p), Ty::Channel(_)) => {
                if let Some(handle) = self.locals.get(&p.slot).cloned() {
                    self.temps.insert(t, handle);
                } else {
                    self.fresh_channel(t);
                    self.locals.insert(p.slot, Channel(t));
                }
                return;
            }
            Action::Store(p, Operand::Nil) if matches!(f.ty(p), Ty::Channel(_)) => {
                self.locals.insert(p.slot, NilChannel);
                return;
            }
            Action::CloseChannel(handle) => {
                if let Some(Channel(token)) = self.operand_fact(handle) {
                    for fact in self.locals.values_mut().chain(self.temps.values_mut()) {
                        if *fact == Channel(token) {
                            *fact = ClosedChannel(Some(inst.at));
                        }
                    }
                }
                return;
            }
            Action::Length(_, s, _) if matches!(f.locals[s].ty, Ty::Channel(_)) => return,
            Action::Load(t, p) => (t, self.load(f, p, loans)),
            Action::RangeLoad(t, p) => (t, self.uniform_element(f, p.slot, loans).map(Integer)),
            Action::Store(p, x) => {
                let p = element_place(f, p, loans);
                if let (Some(index), Ty::Buffer(_)) = (p.index, f.locals[p.slot].ty) {
                    // Byte stores check their range before execution. Their
                    // successful reads use the same integer facts as []int.
                    self.store_word(f, p.slot, self.number(index), self.number(x), loans);
                    return;
                }
                let p = root(p, loans);
                if let Some(index) = p.index {
                    self.write_member(f, p, index, self.number(x));
                } else {
                    self.forget_extent(p.slot);
                    if let Some(mut fact) = self.operand_fact(x) {
                        // make(map[string]int) lowers to an empty buffer.
                        if matches!(f.locals[p.slot].ty, Ty::Map(_))
                            && matches!(fact, Buffer { len: Some(0), .. })
                        {
                            fact = Fact::empty_map();
                        }
                        if let Fact::End { ref mut saved, .. } = fact {
                            if self.track_sizes && saved.is_none() {
                                *saved = Some(Scalar {
                                    slot: p.slot,
                                    offset: 0,
                                });
                                self.extent_sources.insert(p.slot);
                            }
                        }
                        self.locals.insert(p.slot, fact);
                    } else {
                        self.locals.remove(&p.slot);
                    }
                }
                return;
            }
            Action::ByteLiteral(t, ref bytes) => (t, Some(Fact::literal(bytes, false, inst.at))),
            Action::StaticText(slot, ref text) => {
                self.locals.insert(slot, Fact::text(text, inst.at));
                return;
            }
            Action::OwnedText(t, ref text) => (t, Some(Fact::text(text, inst.at))),
            Action::Move(t, s) => {
                if matches!(f.locals[s].ty, Ty::Buffer(_)) {
                    self.remember_length(s);
                }
                self.forget_extent(s);
                (t, self.locals.remove(&s))
            }
            Action::MapSet(s, ref key, value) => {
                let owner = root(Place::local(s), loans).slot;
                let key = self.known_key(f, s, key, loans);
                // On owner maps the optional integer is a known element
                // length. Capacity and bytes are never inferred from length.
                let entry = value.map_or(Entry::Missing, |v| {
                    Entry::Present(match self.operand_fact(v) {
                        Some(Buffer { len, .. }) => len,
                        _ => self.number(v),
                    })
                });
                self.update_key(owner, key.as_deref(), entry);
                return;
            }
            Action::MapBind(s, _, t) => {
                self.forget_extent(s);
                self.locals.remove(&s);
                if let Some(fact @ Buffer { .. }) = self.temps.get(&t) {
                    self.locals.insert(s, fact.clone());
                }
                return;
            }
            Action::MapLookup(t, _, s, ref key) | Action::MapTake(t, _, s, ref key) => {
                let owner = root(Place::local(s), loans).slot;
                let key = self.known_key(f, s, key, loans);
                let entry = self.map_keys(owner).and_then(|map| match &key {
                    Some(k) => map.get(k),
                    None if map.exact && map.minimum == 0 => Some(Entry::Missing),
                    None => None,
                });
                let ok = match inst.op {
                    Action::MapLookup(_, ok, ..) => ok,
                    Action::MapTake(_, ok, ..) => {
                        self.update_key(owner, key.as_deref(), Entry::Missing);
                        Some(ok)
                    }
                    _ => unreachable!(),
                };
                let (present, value) = match entry {
                    Some(Entry::Missing) => (false, Some(0)),
                    Some(Entry::Present(value)) => (true, value),
                    None => return,
                };
                if let Some(flag) = ok {
                    self.temps.insert(flag, Integer(i64::from(present)));
                }
                let Ty::Map(m)=f.locals[s].ty else{unreachable!()};
                let result = match m.item.ty() {
                    Ty::OwnedRecord(..) => None,
                    Ty::String | Ty::Owners(..) | Ty::Buffer(_) => {
                        Some(Fact::buffer(value, (!present).then_some(0)))
                    }
                    _ => value.map(Integer),
                };
                (t, result)
            }
            Action::Vacant(s, _, n) => {
                self.forget_extent(s);
                self.locals
                    .insert(s, Fact::buffer(Some(n as i64), Some(n as i64)));
                return;
            }
            Action::CloneOwners(t, s) => {
                let n = self.buffer(extent_owner(f, s, loans)).0;
                (t, Some(Fact::buffer(n, n)))
            }
            Action::NewOwners(t, _, n, c) => {
                (t, Some(Fact::buffer(self.number(n), self.number(c))))
            }
            Action::PushOwner(t, _, Operand::Temp(old), _) => {
                let Some(&Buffer{len,cap,..})=self.temps.get(&old) else{return};
                let size = len.and_then(|n| n.checked_add(1));
                // Mirror the one-element case of Go nextslicecap. Growth
                // happens only at the current end of the reservation.
                let capacity = match (size, cap) {
                    (Some(n), Some(c)) if n <= c => Some(c),
                    (Some(_), Some(0)) => Some(1),
                    (Some(_), Some(c)) if c < 256 => c.checked_mul(2),
                    (Some(_), Some(c)) => c.checked_add(768).and_then(|x| c.checked_add(x >> 2)),
                    _ => None,
                };
                (t, Some(Fact::buffer(size, capacity)))
            }
            Action::TakeOwner(_, p) => {
                if matches!(f.locals[p.slot].ty, Ty::Owners(_, None)) {
                    let (len, cap) = self.buffer(p.slot);
                    self.forget_extent(p.slot);
                    self.locals.insert(
                        p.slot,
                        Fact::buffer(len.and_then(|n| n.checked_sub(1)), cap),
                    );
                }
                return;
            }
            Action::Make(t, _, n, c) => (
                t,
                Some(Buffer {
                    start: None,
                    contents: Some(Contents::Zeroes),
                    len: self.number(n),
                    cap: self.number(c),
                    source: self.size_source(n),
                    cap_source: self.size_source(c),
                    sizes: Sizes {
                        length: self.size_operand(n, inst.at),
                        capacity: self.size_operand(c, inst.at),
                    },
                }),
            ),
            Action::Append(t, _, Operand::Temp(src), x) => {
                (t, self.append_elements(src, inst.at, [self.number(x)]))
            }

            Action::Length(t, s, _) if matches!(f.locals[s].ty, Ty::Array(..)) => {
                let Ty::Array(n, _) = f.locals[s].ty else { unreachable!() };
                (t, Some(Integer(n as i64)))
            }
            Action::Length(t, s, capacity) => {
                let owner = extent_owner(f, s, loans);
                (t, Some(self.bound_fact(owner, capacity, inst.at)))
            }

            // Both conversions preserve the numeric value on every continuing
            // path. A uint32 arithmetic operation can wrap, so only signed
            // arithmetic below propagates offsets from an unknown base.
            Action::Convert(t, x, _, _) => (t, self.operand_fact(x)),
            Action::FloatCast(t, x, from, to) => (
                t,
                self.number(x)
                    .and_then(|n| crate::Float::convert(from, to, n, inst.at, false).ok())
                    .map(Integer),
            ),
            Action::FloatNeg(t, x, k) => (t, self.number(x).map(|n| Integer(k.negative(n)))),
            Action::Compute(t, op, x, y, Ty::Float(k)) => {
                let (Some(a),Some(b))=(self.number(x),self.number(y)) else {return};
                (t, k.eval(op, a, b, inst.at, false).ok().map(Integer))
            }

            Action::ShiftCount(t, x) => (
                t,
                self.number(x).map(|n| Integer((n as u64).min(64) as i64)),
            ),
            Action::Compute(t, op @ (Op::Add | Op::Sub), x, y, Ty::INT)
                if self.number(x).is_none() || self.number(y).is_none() =>
            {
                let fact = match (op, self.number(x), self.number(y)) {
                    (Op::Add, Some(k), _) => self.offset_by(y, k),
                    (Op::Add, _, Some(k)) => self.offset_by(x, k),
                    (Op::Sub, _, Some(k)) => k.checked_neg().and_then(|d| self.offset_by(x, d)),
                    _ => None,
                };
                (t, fact)
            }
            Action::Compute(t, op, left, right, ty) => {
                let (Some(x),Some(y)) = (self.number(left),self.number(right)) else { return };
                let unsigned = ty == crate::Integer::Uint64.ty();
                let n = match op {
                    Op::Add => x.wrapping_add(y),
                    Op::Sub => x.wrapping_sub(y),
                    Op::Mul => x.wrapping_mul(y),
                    Op::BitAnd => x & y,
                    Op::BitOr => x | y,
                    Op::BitXor => x ^ y,
                    Op::BitClear => x & !y,
                    Op::Shl | Op::Shr if y < 0 => return,
                    Op::Shl | Op::Shr => op.shifted(x, y, ty),
                    // A later loop iteration can invalidate the initial zero.
                    // Diagnose it only after the data flow has converged.
                    Op::Div | Op::Rem if y == 0 => return,
                    Op::Div if unsigned => ((x as u64) / (y as u64)) as i64,
                    Op::Rem if unsigned => ((x as u64) % (y as u64)) as i64,
                    Op::Div => x.wrapping_div(y),
                    Op::Rem => x.wrapping_rem(y),
                    Op::Eq => i64::from(x == y),
                    Op::Ne => i64::from(x != y),
                    Op::Lt if unsigned => i64::from((x as u64) < (y as u64)),
                    Op::Lt => i64::from(x < y),
                    Op::Le if unsigned => i64::from((x as u64) <= (y as u64)),
                    Op::Le => i64::from(x <= y),
                    Op::Gt if unsigned => i64::from((x as u64) > (y as u64)),
                    Op::Gt => i64::from(x > y),
                    Op::Ge if unsigned => i64::from((x as u64) >= (y as u64)),
                    Op::Ge => i64::from(x >= y),
                };
                let value = if let Ty::Number(k) = ty { k.wrap(n) } else { n };
                let source = match op {
                    Op::Add
                    | Op::Sub
                    | Op::Mul
                    | Op::Div
                    | Op::Rem
                    | Op::BitAnd
                    | Op::BitOr
                    | Op::BitXor
                    | Op::BitClear
                    | Op::Shl
                    | Op::Shr => self.arithmetic_source(left, right),
                    _ => None,
                };
                (
                    t,
                    Some(match source {
                        Some(call) => Fact::SequenceResult { value, call },
                        None => Integer(value),
                    }),
                )
            }
            Action::Call(_, ref name, ref args) if name == "maps.Copy" => {
                let [Argument::Borrow(dst, true, _), Argument::Borrow(src, false, _)] = args.as_slice() else { unreachable!() };
                let dst = root(*dst, loans).slot;
                let src = root(*src, loans).slot;
                let keys = match self.locals.get(&src) {
                    Some(Fact::Map { keys, .. }) => Rc::clone(keys),
                    _ => Rc::default(),
                };
                let old = self.map_keys(dst);
                if !keys.complete()
                    || keys.entries.iter().any(|(k, entry)| {
                        matches!(entry, Entry::Present(_))
                            && !matches!(old.and_then(|m| m.get(k)), Some(Entry::Present(_)))
                    })
                {
                    self.forget_map_length(dst);
                }
                self.map_mut(dst).copy_from(&keys);
                return;
            }
            Action::Call(ref results, ref name, ref args) if name == "maps.Clone" => {
                let [(dst, _)] = results.as_slice() else { return };
                let [Argument::Borrow(p, false, _)] = args.as_slice() else { return };
                let owner = root(*p, loans).slot;
                let keys = match self.locals.get(&owner) {
                    Some(Fact::Map { keys, .. }) => Rc::clone(keys),
                    _ => Rc::default(),
                };
                let source = Some(self.length_source(owner).owner());
                (*dst, Some(Fact::Map { keys, source }))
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
                let known = |len| Fact::buffer(Some(len), (*ty != Ty::String).then_some(len));
                let fact = match args.as_slice() {
                    [Argument::StaticString(text)] => Fact::text(text, inst.at),
                    [Argument::Borrow(p, false, _)] if p.index.is_none() => {
                        let owner = extent_owner(f, p.slot, loans);
                        match self.buffer(owner).0 {
                            Some(n) => {
                                let mut fact = known(n);
                                if let Buffer { contents, .. } = &mut fact {
                                    *contents = self.contents(owner).cloned();
                                }
                                fact
                            }
                            None => Buffer {
                                start: None,
                                contents: self.contents(owner).cloned(),
                                len: None,
                                cap: None,
                                // A clone has exactly enough capacity for its length.
                                source: Some(self.length_source(owner)),
                                cap_source: Some(self.length_source(owner)),
                                sizes: Sizes {
                                    length: self.sizes(owner).length,
                                    capacity: self.sizes(owner).length,
                                },
                            },
                        }
                    }
                    _ => return,
                };
                (*dst, Some(fact))
            }
            // These routines only reorder elements. They preserve both
            // numeric bounds and saved ends of dynamically sized buffers.
            Action::Call(_, ref name, _) if reorders_elements(name) => {
                return;
            }
            Action::Call(_, _, ref args) => {
                for arg in args {
                    let Argument::Borrow(p,true,_) = arg else { continue };
                    let p = element_place(f, *p, loans);
                    // A projected descriptor is independent of its owner.
                    if matches!(f.locals[p.slot].ty, Ty::Buffer(_))
                        && (p.index.is_some()
                            || matches!(loans[extent_owner(f, p.slot, loans)], Some(loan) if loan.bounds.is_some()))
                    {
                        continue;
                    }
                    let p = root(p, loans);
                    if let Some(index) = p.index {
                        self.write_member(f, p, index, None);
                        continue;
                    }
                    // A helper or worker may use the associated lock via L.
                    if f.locals[p.slot].ty == Ty::Cond {
                        if let Some(&Fact::CondOn(lock)) = self.locals.get(&p.slot) {
                            self.locals.remove(&lock);
                        } else {
                            // A branch can merge conditions with different locks.
                            self.locals
                                .retain(|_, fact| !matches!(fact, Fact::LockMode(_)));
                        }
                    }
                    // A mutable call can invalidate every fact about the argument.
                    self.forget_extent(p.slot);
                    self.locals.remove(&p.slot);
                }
                return;
            }
            _ => return,
        };
        if let Some(fact) = fact {
            self.extent_sources.extend(fact.dependencies());
            self.temps.insert(t, fact);
        }
    }

    // Preserve the relation to each intermediate view. For example, an
    // index into trim(trim(a)) can be expressed using either len(a) or
    // the length of the first result. Only follow live size facts.
    fn reaches_extent(
        &self,
        mut bound: Extent,
        slot: Slot,
        is_capacity: bool,
        amount: i64,
    ) -> bool {
        let mut total = 0_i64;
        for _ in 0..=self.locals.len() {
            let Extent::Offset { owner, capacity, offset } = bound else { break };
            let Some(sum) = total.checked_add(offset) else { break };
            total = sum;
            if owner == slot && capacity == is_capacity {
                return amount >= total;
            }
            bound = if capacity {
                self.capacity_source(owner)
            } else {
                self.length_source(owner)
            };
        }
        false
    }

    fn invalid_end(
        &self,
        target: Slot,
        owner: Slot,
        capacity: bool,
    ) -> Option<(&'static str, String)> {
        // Compare the actual owners at the access, after any intervening
        // transfer, append or replacement has invalidated its dependents.
        let length = self.length_source(target);
        let origin = self.length_source(owner);
        let what = if capacity { "capacity" } else { "length" };
        if length == origin {
            let reason = if capacity {
                "index equals capacity, which is at least the length"
            } else {
                "index equals the length"
            };
            let note = if owner == target {
                format!("{what} of this value read here")
            } else {
                format!("{what} read here from a value with the same length")
            };
            return Some((reason, note));
        }
        if capacity && length == self.capacity_source(owner) {
            return Some((
                "index equals the length",
                "capacity used as the buffer length read here".into(),
            ));
        }
        if let Extent::Capacity(s) = origin {
            if self.length_source(s) == length {
                return Some((
                    "index is at least the length",
                    format!("{what} read here from a buffer sized to the source capacity"),
                ));
            }
        }
        if let Extent::Offset {
            owner: s,
            capacity: cap,
            offset,
        } = origin
        {
            if offset > 0
                && (self.length_source(s) == length || (cap && self.capacity_source(s) == length))
            {
                return Some((
                    "index exceeds the length",
                    format!("{what} read from a larger buffer here"),
                ));
            }
        }
        if let Some(larger) = self.sizes(owner).length {
            let target_sizes = self.sizes(target);
            for size in [target_sizes.length, target_sizes.capacity]
                .into_iter()
                .flatten()
            {
                if larger.value == size.value || larger.value.excess(size.value).is_some() {
                    return Some((
                        "index is at least the length",
                        format!("this {what} reaches the upper bound of the target"),
                    ));
                }
            }
        }
        let bound = self.capacity_source(target);
        if bound == origin || (capacity && bound == self.capacity_source(owner)) {
            let reason = if capacity && bound != self.capacity_source(owner) {
                "index is at least the buffer capacity"
            } else {
                "index equals the buffer capacity"
            };
            return Some((
                reason,
                format!("{what} read here reaches the reserved capacity"),
            ));
        }
        None
    }

    fn check_growth(&self, src: Temp, count: i64, at: Span) -> Result<()> {
        let Some(&Fact::Buffer { len: Some(n), cap, .. }) = self.temps.get(&src) else {
            return Ok(());
        };
        if let Some(c) = cap {
            if c > MAX_CAP / 2 && n > c - count {
                return Err(at.error(
                    "E105",
                    format!("growing capacity {c} would exceed {MAX_CAP} elements"),
                ));
            }
        } else if n > MAX_CAP - count {
            // Even the largest legal capacity cannot hold the new length.
            return Err(at
                .error(
                    "E105",
                    format!("buffer length {n} plus {count} would exceed {MAX_CAP} elements"),
                )
                .help("reduce the buffer length before appending"));
        }
        Ok(())
    }

    fn validate(
        &self,
        f: &Function,
        i: usize,
        access: &[(Place, bool)],
        loans: &[Option<Loan>],
        results: &view_bounds::Results,
    ) -> Result<()> {
        let inst = &f.code[i];
        let at = inst.at;
        // The compiler emits this access only after a successful range
        // test. For a known empty buffer its body is unreachable.
        if matches!(inst.op, Action::RangeLoad(..)) {
            return Ok(());
        }
        // Even a discarded result must fit inside the borrowed input.
        // An exclusive callee might grow its receiver before returning.
        if let Action::Call(_, name, args) = &inst.op {
            if let Some((slot, delta)) = self.wait_delta(name, args, loans) {
                let max = i64::from(i32::MAX);
                if !(-max..=max).contains(&delta) {
                    return Err(at.error("E104", "WaitGroup.Add delta exceeds the counter range"));
                }
                if let Some(Fact::WaitCount(n)) = self.locals.get(&slot) {
                    let updated = n.saturating_add(delta);
                    if !(0..=max).contains(&updated) {
                        return Err(at.error("E104", format!("{name} changes the manual counter from {n} to {updated}"))
                            .help("balance each Done with a prior Add and keep the counter between 0 and 2147483647"));
                    }
                }
            }
            if matches!(name.as_str(), "context.cancel" | "context.cancelCause") {
                if let Some(Argument::Borrow(p, _, _)) = args.first() {
                    if matches!(
                        self.locals.get(&root(*p, loans).slot),
                        Some(Fact::NilCancel)
                    ) {
                        return Err(at
                            .error("E210", "cannot call an uninitialized cancellation function")
                            .help("use the cancel function returned by a context constructor"));
                    }
                }
            }
            if name == "sync.Pool.New" {
                if let [Argument::Borrow(p, _, _)] = args.as_slice() {
                    let slot = root(*p, loans).slot;
                    if matches!(self.locals.get(&slot), Some(Fact::PoolFactory(false))) {
                        return Err(at
                            .error("E210", "sync.Pool.New has no assigned factory")
                            .help("assign a func() []byte to New or use Get for an empty buffer"));
                    }
                }
            }
            self.lock_step(name, args, loans, at)?;
            self.slice_edit(name, args, f, loans, at)?;
            if name == "strings.NewReplacer" {
                if let [Argument::Value(x, _, pos)] = args.as_slice() {
                    if let Some(Fact::Buffer { len: Some(n), .. }) = self.operand_fact(*x) {
                        if n % 2 != 0 {
                            return Err(pos
                                .error(
                                    "E102",
                                    format!("strings.NewReplacer needs pairs, got {n} strings"),
                                )
                                .help("supply a replacement after each search string"));
                        }
                    }
                }
            }
            if let (Some("Grow"), [Argument::Borrow(p, _, _), Argument::Value(n, _, pos)]) =
                (byte_buffer::builder_method(f, name, args), args.as_slice())
            {
                let size = self.buffer(extent_owner(f, p.slot, loans)).0.unwrap_or(0);
                if let Some(count) = self.number(*n).filter(|&n| n < 0 || n > MAX_CAP - size) {
                    let d = pos
                        .error(
                            "E105",
                            format!("strings.Builder.Grow cannot reserve {count} more bytes"),
                        )
                        .help("use a nonnegative count within the remaining buffer limit");
                    return Err(self.explain(f, *n, d));
                }
            }
            if name == "internal.checkChunk" {
                if let [Argument::Value(step, _, pos)] = args.as_slice() {
                    if let Some(n) = self.number(*step).filter(|&n| n < 1) {
                        let error = pos
                            .error(
                                "E105",
                                format!("slices.Chunk requires a positive size, got {n}"),
                            )
                            .help("use a chunk size of at least one");
                        return Err(self.explain(f, *step, error));
                    }
                }
            }
            if let Some(size) = self.transform_size(name, args, at, f, loans) {
                if !(0..=i128::from(MAX_CAP)).contains(&size) {
                    let (count, pos) = match args.last() {
                        Some(Argument::Value(n, _, pos)) => (Some(*n), *pos),
                        _ => (None, at),
                    };
                    let help = if size < 0 {
                        "use a nonnegative repeat count"
                    } else {
                        "reduce the count or the size of each copy"
                    };
                    let d = pos
                        .error(
                            "E105",
                            format!("{name} result length {size} is outside 0..={MAX_CAP}"),
                        )
                        .help(help);
                    return Err(match count {
                        Some(n) => self.explain(f, n, d),
                        None => d,
                    });
                }
            }
            if let Some(bounds) = results.get(name) {
                for arg in args {
                    let Argument::Borrow(p, false, pos) = arg else { continue };
                    let owner = extent_owner(f, p.slot, loans);
                    let (len, cap) = self.buffer(owner);
                    let Some(limit) = len.or(cap) else { continue };
                    let need = bounds.required();
                    if need > limit {
                        return Err(pos.error("E104", format!("returned view requires at least {need} elements, input has at most {limit}"))
                            .help("pass a longer input or reduce the returned slice bounds"));
                    }
                    if let Some(start) = bounds.skip(len) {
                        self.check_boundary(owner, start, *pos)?;
                        let size = match bounds.length {
                            Some(view_bounds::Length::Fixed(n)) => Some(n),
                            Some(view_bounds::Length::ShorterBy(n)) => {
                                len.and_then(|x| x.checked_sub(n))
                            }
                            None => None,
                        };
                        if let Some(end) = size.and_then(|n| start.checked_add(n)) {
                            self.check_boundary(owner, end, *pos)?;
                        }
                    }
                }
                if let Some(range) = bounds.interval(args, at) {
                    let owner = extent_owner(f, range.owner, loans);
                    match range.high {
                        Upper::End => self.check_slice(f, owner, range.low, None)?,
                        Upper::Index(high) => self.check_slice(f, owner, range.low, Some(high))?,
                        Upper::Count(count) => self.check_window(f, owner, range.low, count)?,
                    }
                }
            }
        }
        let check_byte = |x| {
            if let Some(n) = self.number(x) {
                if !(0..=255).contains(&n) {
                    let error = at
                        .error("E105", format!("byte value {n} is outside 0..=255"))
                        .help(if matches!(inst.op, Action::CheckByte(_)) {
                            "search for a byte value from 0 through 255"
                        } else {
                            "use an integer buffer if the value needs more than one byte"
                        });
                    return Err(self.explain(f, x, error));
                }
            }
            Ok(())
        };
        for &(p, _) in access {
            if let (Ty::Owners(_, None) | Ty::Buffer(_) | Ty::String, Some(index)) =
                (f.locals[p.slot].ty, p.index)
            {
                let s = extent_owner(f, p.slot, loans);
                let (len, cap) = self.buffer(s);
                self.check_access(at, index, len, cap)
                    .map_err(|d| self.explain(f, index, d))?;
                if let Operand::Temp(t) = index {
                    if let Some(&Fact::Scalar(x)) = self.temps.get(&t) {
                        let sizes = self.sizes(s);
                        // An exact match explains the failure more directly than
                        // the difference from the other allocation argument.
                        for (kind, size) in [("length", sizes.length), ("capacity", sizes.capacity)]
                        {
                            let Some(arg) = size else { continue };
                            if x != arg.value && x.excess(arg.value).is_none() {
                                continue;
                            }
                            let (limit, note) = match arg.origin {
                                SizeOrigin::Make => continue,
                                SizeOrigin::Slice => (
                                    format!("the slice {kind}"),
                                    format!("the slice sets this {kind}"),
                                ),
                                SizeOrigin::SavedLength => {
                                    ("the saved length".into(), "the length is read here".into())
                                }
                                SizeOrigin::Append => (
                                    "the length after append".into(),
                                    "this append sets the new length".into(),
                                ),
                            };
                            return Err(at
                                .error("E104", format!("index reaches or exceeds {limit}"))
                                .note(arg.at, note)
                                .help("use an index strictly less than the length"));
                        }
                        if let Some(n) = sizes.length.filter(|n| n.value == x) {
                            return Err(at
                                .error("E104", "index equals the length passed to make")
                                .note(n.at, "this allocation used the same value as its length")
                                .help("use an index strictly less than the length"));
                        }
                        if let Some(c) = sizes.capacity.filter(|c| c.value == x) {
                            return Err(at
                                .error("E104", "index equals the capacity passed to make, which is at least the length")
                                .note(c.at, "this allocation used the same value as its capacity")
                                .help("use an index strictly less than the length"));
                        }
                        for (kind, argument) in
                            [("length", sizes.length), ("capacity", sizes.capacity)]
                        {
                            let Some(arg) = argument else { continue };
                            if let Some(delta) = x.excess(arg.value) {
                                return Err(at
                                    .error("E104", format!("index adds {delta} to the {kind} passed to make and cannot be in bounds"))
                                    .note(arg.at, format!("the allocation sets the {kind} here"))
                                    .help("use an index strictly less than the length"));
                            }
                        }
                    }
                    if let Some(&Fact::End {
                        owner,
                        capacity,
                        offset,
                        at: read,
                        ..
                    }) = self.temps.get(&t)
                    {
                        // An allocation sized to len(src) + 1 permits index
                        // len(src), but excludes len(src) + 1 and above.
                        if [self.length_source(s), self.capacity_source(s)]
                            .into_iter()
                            .any(|bound| self.reaches_extent(bound, owner, capacity, offset))
                        {
                            if matches!(loans[s], Some(loan) if loan.bounds.is_some()) {
                                return Err(at
                                    .error("E104", "index reaches or exceeds the slice bounds")
                                    .note(
                                        read,
                                        "this bound and the offset reach the end of the slice",
                                    )
                                    .help("use an index strictly less than the length"));
                            }
                            return Err(at
                                .error("E104", "index reaches or exceeds the size passed to make")
                                .note(
                                    read,
                                    "this bound plus the offset reaches the allocation limit",
                                )
                                .help("use an index strictly less than the length"));
                        }
                        // A negative offset may point inside the original buffer.
                        // Only a matching reduced extent above proves failure.
                        if offset < 0 {
                            continue;
                        }
                        if let Some((reason, note)) = self.invalid_end(s, owner, capacity) {
                            let message = if offset == 0 {
                                reason.to_owned()
                            } else {
                                format!("adding {offset} to this bound puts the index past the length or makes it negative on overflow")
                            };
                            return Err(at
                                .error("E104", message)
                                .note(read, note)
                                .help("use an index strictly less than the length"));
                        }
                    }
                }
            }
        }

        match inst.op {
            Action::Slice(_, slot, lower, upper) => {
                self.check_slice(f, extent_owner(f, slot, loans), lower, Some(upper))?;
            }
            Action::Call(_, ref name, ref args)
                if matches!(name.as_str(), "heap.Fix" | "heap.Remove") =>
            {
                if let [_, Argument::Value(index, _, pos)] = args.as_slice() {
                    if matches!(self.number(*index), Some(i) if i < 0) {
                        return Err(pos
                            .error("E104", format!("{name} requires a nonnegative index"))
                            .help("use an index below the current heap length"));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(name.as_str(), "time.NewTicker" | "time.Ticker.Reset") =>
            {
                if let Some(Argument::Value(period, _, pos)) = args.last() {
                    if matches!(self.number(*period), Some(n) if n <= 0) {
                        return Err(pos.error("E104", format!("{name} requires a positive period"))
                            .help("use a duration greater than zero, or time.Tick to disable nonpositive periods"));
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "tabwriter.NewWriter" => {
                for (arg, (label, max)) in args.iter().skip(1).zip([
                    ("minimum width", MAX_CAP),
                    ("tab width", MAX_CAP),
                    ("padding", MAX_CAP),
                    ("padding byte", 255),
                    ("flags", i64::MAX),
                ]) {
                    if let Argument::Value(value, _, pos) = arg {
                        if matches!(self.number(*value), Some(n) if n < 0 || n > max) {
                            return Err(pos
                                .error("E105", format!("invalid tabwriter {label}"))
                                .help(format!("use a {label} from 0 through {max}")));
                        }
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "jsontext.AppendFloat" => {
                if let [_, _, Argument::Value(width, _, pos)] = args.as_slice() {
                    if matches!(self.number(*width), Some(n) if n != 32 && n != 64) {
                        return Err(pos
                            .error(
                                "E105",
                                "jsontext.AppendFloat requires a bit size of 32 or 64",
                            )
                            .help("choose 32 for float32 rounding or 64 for float64"));
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "internal.maphash.checkSeed" => {
                if let [Argument::Value(word, _, pos)] = args.as_slice() {
                    if self.number(*word) == Some(0) {
                        return Err(pos
                            .error("E105", "use of an uninitialized maphash.Seed")
                            .help("initialize the seed with maphash.MakeSeed() or Hash.Seed()"));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "bits.Div"
                        | "bits.Div32"
                        | "bits.Div64"
                        | "bits.Rem"
                        | "bits.Rem32"
                        | "bits.Rem64"
                ) =>
            {
                if let [Argument::Value(hi, ..), _, Argument::Value(y, _, pos)] = args.as_slice() {
                    if let Some(divisor) = self.number(*y) {
                        if divisor == 0 {
                            return Err(
                                pos.error("E107", format!("{name} requires a nonzero divisor"))
                            );
                        }
                        if name.starts_with("bits.Div") {
                            if let Some(high) = self.number(*hi) {
                                if high as u64 >= divisor as u64 {
                                    let high = high as u64;
                                    let divisor = divisor as u64;
                                    return Err(pos.error("E106", format!(
                                        "{name} quotient overflows because divisor {divisor} is no larger than high word {high}"
                                    )).help("use a divisor greater than the high word or call Rem for the remainder"));
                                }
                            }
                        }
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "slices.Min" | "slices.Max" | "slices.MinFunc" | "slices.MaxFunc"
                ) =>
            {
                if let Some(Argument::Borrow(p, false, _)) = args.first() {
                    let slot = extent_owner(f, p.slot, loans);
                    let (len, cap) = self.buffer(slot);
                    if len == Some(0) || cap == Some(0) {
                        return Err(at
                            .error("E104", format!("{name} requires a nonempty input"))
                            .note(f.locals[slot].at, "the input buffer is declared here")
                            .help("provide at least one element before selecting an extremum"));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "bytes.Buffer.WriteByte" | "bytes.Buffer.ReadBytes" | "bytes.Buffer.ReadString"
                ) || byte_buffer::builder_method(f, name, args) == Some("WriteByte") =>
            {
                if let Some(Argument::Value(x, Ty::INT, _)) = args.get(1) {
                    check_byte(*x)?;
                }
            }
            Action::Call(_, ref name, ref args)
                if name == "bytes.Buffer.String"
                    || byte_buffer::builder_method(f, name, args) == Some("String") =>
            {
                if let Some(Argument::Borrow(recv, false, _)) = args.first() {
                    let slot = extent_owner(f, recv.slot, loans);
                    let invalid = match (self.buffer(slot).0, self.contents(slot)) {
                        (Some(n), Some(Contents::Literal(data))) => data
                            .interval(n)
                            .map(|bytes| bytes.contains(&0) || std::str::from_utf8(bytes).is_err())
                            .unwrap_or(false),
                        (Some(n), Some(data)) => n > 0 && data.byte(0) == Some(0),
                        _ => false,
                    };
                    if invalid {
                        if name != "bytes.Buffer.String" {
                            return Err(at
                                .error("E105", "strings.Builder contains invalid UTF-8 or NUL")
                                .note(f.locals[slot].at, "the builder is bound here")
                                .help("write complete, non-NUL UTF-8 before calling String"));
                        }
                        return Err(at.error("E105", "buffer contains invalid UTF-8 or NUL")
                            .note(f.locals[slot].at, "the byte buffer is bound here")
                            .help("use Bytes for arbitrary binary data or ReadString to handle a text error"));
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "csv.Reader.FieldPos" => {
                if let Some(Argument::Value(x, Ty::INT, pos)) = args.get(1) {
                    if matches!(self.number(*x), Some(n) if !(0..i64::MAX / 16).contains(&n)) {
                        return Err(pos
                            .error("E104", "CSV field index cannot fit the position table")
                            .help("use a zero-based index within the last record"));
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "bytes.Buffer.Next" => {
                if let Some(Argument::Value(x, Ty::INT, pos)) = args.get(1) {
                    if matches!(self.number(*x), Some(n) if n < 0) {
                        return Err(pos
                            .error("E104", "cannot read a negative byte count")
                            .help("pass zero or a positive count to Next"));
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "bytes.Buffer.Truncate" => {
                if let [Argument::Borrow(recv, true, _), Argument::Value(x, Ty::INT, pos)] =
                    args.as_slice()
                {
                    let slot = extent_owner(f, recv.slot, loans);
                    let (len, cap) = self.buffer(slot);
                    if let Some(n) = self.number(*x) {
                        if n < 0 || matches!(len.or(cap), Some(limit) if n > limit) {
                            return Err(pos
                                .error("E104", format!("cannot truncate this buffer to {n} bytes"))
                                .note(f.locals[slot].at, "the buffer is declared here")
                                .help(
                                    "use a byte count between zero and the current buffer length",
                                ));
                        }
                    }
                }
            }
            Action::Call(_, ref name, ref args) if name == "utf8.EncodeRune" => {
                if let [Argument::Borrow(dst, true, pos), Argument::Value(r, Ty::INT, _)] =
                    args.as_slice()
                {
                    let slot = extent_owner(f, dst.slot, loans);
                    let (len, cap) = self.buffer(slot);
                    // The encoder substitutes U+FFFD outside the Unicode range.
                    let minimum = match self.number(*r) {
                        None | Some(0..=127) => 1,
                        Some(128..=2047) => 2,
                        Some(65536..=1114111) => 4,
                        _ => 3,
                    };
                    if let Some(limit) = len.or(cap).filter(|&n| n < minimum) {
                        return Err(pos.error("E104", format!(
                            "utf8.EncodeRune requires at least {minimum} bytes, destination has {limit}"
                        ))
                        .note(f.locals[slot].at, "the destination is bound here")
                        .help("provide utf8.UTFMax writable bytes for any code point"));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "ascii85.Encode"
                        | "hex.Encode"
                        | "hex.Decode"
                        | "base32.StdEncoding.Encode"
                        | "base32.HexEncoding.Encode"
                        | "base32.StdEncoding.Decode"
                        | "base32.HexEncoding.Decode"
                        | "base64.StdEncoding.Encode"
                        | "base64.URLEncoding.Encode"
                        | "base64.StdEncoding.Decode"
                        | "base64.URLEncoding.Decode"
                        | "base64.RawStdEncoding.Encode"
                        | "base64.RawURLEncoding.Encode"
                        | "base64.RawStdEncoding.Decode"
                        | "base64.RawURLEncoding.Decode"
                ) =>
            {
                if let [Argument::Borrow(dst, true, pos), Argument::Borrow(src, false, _)] =
                    args.as_slice()
                {
                    let dst = extent_owner(f, dst.slot, loans);
                    let src = extent_owner(f, src.slot, loans);
                    let (len, cap) = self.buffer(dst);
                    if let (Some(n), Some(limit)) = (
                        self.buffer(src).0.filter(|&n| n > 0 && n <= MAX_CAP),
                        len.or(cap),
                    ) {
                        let (minimum, size) = match name.as_str() {
                            "hex.Encode" => (n * 2, "hex.EncodedLen"),
                            "hex.Decode" => {
                                // Each valid pair writes, even before an odd
                                // or corrupt suffix. Stop at the first unknown.
                                let mut valid = 0;
                                if let Some(bytes) = self.contents(src) {
                                    while valid < n
                                        && matches!(bytes.byte(valid), Some(b) if b.is_ascii_hexdigit())
                                    {
                                        valid += 1;
                                    }
                                }
                                (valid / 2, "hex.DecodedLen")
                            }
                            "ascii85.Encode" => (
                                Contents::ascii85_minimum(n, self.contents(src)),
                                "ascii85.MaxEncodedLen",
                            ),
                            "base32.StdEncoding.Encode" | "base32.HexEncoding.Encode" => {
                                ((n + 4) / 5 * 8, "EncodedLen")
                            }
                            "base32.StdEncoding.Decode" | "base32.HexEncoding.Decode" => {
                                let hex = name == "base32.HexEncoding.Decode";
                                let written =
                                    self.contents(src).map_or(0, |c| c.base32_minimum(n, hex));
                                (written, "DecodedLen")
                            }
                            "base64.StdEncoding.Encode" | "base64.URLEncoding.Encode" => {
                                ((n + 2) / 3 * 4, "EncodedLen")
                            }
                            "base64.RawStdEncoding.Encode" | "base64.RawURLEncoding.Encode" => {
                                ((n * 4 + 2) / 3, "EncodedLen")
                            }
                            _ => {
                                let url = name.ends_with("URLEncoding.Decode");
                                let raw = name.starts_with("base64.Raw");
                                let written = self
                                    .contents(src)
                                    .map_or(0, |c| c.base64_minimum(n, url, raw));
                                (written, "DecodedLen")
                            }
                        };
                        if limit < minimum {
                            let message = format!(
                                "{name} requires at least {minimum} bytes, destination has at most {limit}"
                            );
                            return Err(pos
                                .error("E104", message)
                                .note(f.locals[dst].at, "the destination is bound here")
                                .help(format!(
                                    "allocate {size}(len(src)) bytes for the destination"
                                )));
                        }
                    }
                }
            }
            Action::Call(_, ref name, ref args) if varint::writer(name) => {
                if let [Argument::Borrow(p, true, pos), Argument::Value(x, _, _)] = args.as_slice()
                {
                    let slot = extent_owner(f, p.slot, loans);
                    let (len, cap) = self.buffer(slot);
                    let size = self.varint_width(name, *x);
                    if let Some(limit) = len.or(cap).filter(|&n| n < size) {
                        let unit = if size == 1 { "byte" } else { "bytes" };
                        let message = format!(
                            "{name} needs at least {size} {unit}, destination has at most {limit}"
                        );
                        return Err(pos
                            .error("E104", message)
                            .note(f.locals[slot].at, "the destination is bound here")
                            .help("allocate MaxVarintLen64 bytes or append to a growable buffer"));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if ByteOrder::reader(name).is_some() || ByteOrder::writer(name).is_some() =>
            {
                if let Some(Argument::Borrow(p, write, pos)) = args.first() {
                    let slot = extent_owner(f, p.slot, loans);
                    let (len, cap) = self.buffer(slot);
                    let size = ByteOrder::reader(name)
                        .or_else(|| ByteOrder::writer(name))
                        .unwrap()
                        .bytes;
                    if let Some(limit) = len.or(cap).filter(|&n| n < size) {
                        let (buffer, operation) = if *write {
                            ("destination", "encoding")
                        } else {
                            ("input", "decoding")
                        };
                        return Err(pos
                            .error(
                                "E104",
                                format!(
                                    "{name} requires {size} bytes, {buffer} has at most {limit}"
                                ),
                            )
                            .note(f.locals[slot].at, format!("the {buffer} is bound here"))
                            .help(format!(
                                "check the {buffer} length before {operation} a {}-bit word",
                                size * 8
                            )));
                    }
                }
            }
            Action::Call(_, ref name, ref args)
                if matches!(
                    name.as_str(),
                    "http.ResponseWriter.WriteHeader" | "http.Redirect"
                ) =>
            {
                if let Some(Argument::Value(code, Ty::INT, _)) = args.last() {
                    if let Some(n) = self.number(*code) {
                        if !(100..=599).contains(&n) {
                            return Err(
                                at.error("E105", format!("HTTP status {n} is outside 100..=599"))
                            );
                        }
                    }
                }
            }
            Action::Compute(_, Op::Shl | Op::Shr, _, y, _) if matches!(self.number(y), Some(n) if n < 0) =>
            {
                return Err(self.explain(f, y, Op::negative_shift(at)));
            }
            Action::Compute(_, op @ (Op::Div | Op::Rem), _, y, Ty::Number(_))
                if self.number(y) == Some(0) =>
            {
                return Err(self.explain(f, y, op.zero_divisor(at)));
            }
            Action::FloatCast(_, x, from, to) => {
                if let Some(n) = self.number(x) {
                    if let Err(d) = crate::Float::convert(from, to, n, at, false) {
                        return Err(self.explain(f, x, d));
                    }
                }
            }
            Action::Convert(_, x, from, to) => {
                if let Some(n) = self.number(x) {
                    let n = from.number(n);
                    if !to.fits(n) {
                        let error = at
                            .error(
                                "E105",
                                format!(
                                    "cannot convert {n} to {}, expected {}..={}",
                                    to.name(),
                                    to.min(),
                                    to.max()
                                ),
                            )
                            .help("keep the original integer or check its range before converting");
                        return Err(self.explain(f, x, error));
                    }
                }
            }
            Action::MakeChannel(_, cap, message) => {
                let max = crate::Channel::MAX_WORDS / message.words(&f.record_fields);
                if let Some(n) = self.number(cap) {
                    if !(0..=max).contains(&n) {
                        return Err(self.explain(
                            f,
                            cap,
                            at.error(
                                "E105",
                                format!("invalid channel capacity {n}, expected 0..={}", max),
                            ),
                        ));
                    }
                }
            }
            Action::Select(_, ref choices, _) => {
                // A closed send is ready even with a default. Reject only
                // when no other non-nil operation could win successfully.
                let mut closed = None;
                for choice in choices {
                    match self.operand_fact(choice.handle) {
                        Some(Fact::NilChannel) => continue,
                        Some(Fact::ClosedChannel(site)) if choice.send.is_some() => {
                            closed.get_or_insert((choice.at, site));
                        }
                        _ => {
                            closed = None;
                            break;
                        }
                    }
                }
                if let Some((arrow, site)) = closed {
                    let mut d = arrow.error("E208", "select can only send on a closed channel");
                    if let Some(pos) = site {
                        d = d.note(pos, "channel closed here");
                    }
                    return Err(
                        d.help("finish sending before close or remove the closed send case")
                    );
                }
            }
            Action::Send(handle, ..)
            | Action::CloseChannel(handle)
            | Action::CheckClose(handle) => {
                let closing = !matches!(inst.op, Action::Send(..));
                match self.operand_fact(handle) {
                    Some(Fact::ClosedChannel(site)) => {
                        let message = if closing {
                            "cannot close an already closed channel"
                        } else {
                            "cannot send on a closed channel"
                        };
                        let mut error = at.error("E208", message);
                        if let Some(pos) = site {
                            error = error.note(pos, "channel closed here");
                        }
                        return Err(error.help("finish all sends before closing the channel once"));
                    }
                    Some(Fact::NilChannel) if closing => {
                        return Err(at
                            .error("E208", "cannot close a nil channel")
                            .help("initialize the channel with make before closing it"));
                    }
                    _ => {}
                }
            }
            Action::CheckByte(x) => check_byte(x)?,
            Action::Bounds(x, n) => self
                .check_access(at, x, Some(n as i64), None)
                .map_err(|d| self.explain(f, x, d))?,
            Action::TakeOwner(_, p) if matches!(f.locals[p.slot].ty, Ty::Owners(_, None)) => {
                let (len, cap) = self.buffer(p.slot);
                let index = p.index.unwrap();
                self.check_access(at, index, len, cap)
                    .map_err(|d| self.explain(f, index, d))?;
            }
            Action::NewOwners(_, item, _, cap) => {
                let limit = item.max_capacity(&f.record_fields);
                if let Some(n) = self.number(cap) {
                    if !(0..=limit).contains(&n) {
                        return Err(self.explain(
                            f,
                            cap,
                            at.error(
                                "E105",
                                format!("collection capacity {n} is outside 0..={limit}"),
                            ),
                        ));
                    }
                }
                self.check_size_offset(at, "capacity", cap, limit)?;
            }
            Action::Make(_, _, x, y) => {
                let (len, cap) = (self.number(x), self.number(y));
                for (name, operand, value) in [("length", x, len), ("capacity", y, cap)] {
                    if let Some(n) = value {
                        if !(0..=MAX_CAP).contains(&n) {
                            let error = at.error(
                                "E105",
                                format!("buffer {name} {n} is outside 0..={MAX_CAP}"),
                            );
                            return Err(self.explain(f, operand, error));
                        }
                    }
                }
                self.check_size_offset(at, "length", x, cap.unwrap_or(MAX_CAP))?;
                self.check_size_offset(at, "capacity", y, MAX_CAP)?;
                if let (Some(n), Some(c)) = (len, cap) {
                    if n > c {
                        let error = at
                            .error("E105", format!("buffer length {n} exceeds capacity {c}"))
                            .help("reduce the length or reserve at least that many elements");
                        let error = self.explain(f, x, error);
                        return Err(self.explain(f, y, error));
                    }
                } else if let Some(delta) = self.excess_length(x, y) {
                    return Err(at
                        .error("E105", format!("buffer length exceeds capacity by at least {delta} or wraps below zero"))
                        .help("use a length no greater than the reserved capacity"));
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
                self.check_growth(src, 1, at)?;
            }
            Action::Call(_, ref name, ref args) if varint::appender(name) => {
                if let [Argument::Value(Operand::Temp(src), _, _), Argument::Value(x, _, _)] =
                    args.as_slice()
                {
                    self.check_growth(*src, self.varint_width(name, *x), at)?;
                }
            }
            Action::Call(_, ref name, ref args) if ByteOrder::appender(name).is_some() => {
                if let Some(Argument::Value(Operand::Temp(src), _, _)) = args.first() {
                    self.check_growth(*src, ByteOrder::appender(name).unwrap().bytes, at)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn check_index(at: Span, index: Option<i64>, len: Option<i64>, cap: Option<i64>) -> Result<()> {
    // After a successful allocation, 0 <= length <= capacity. A positive
    // capacity is only an upper bound, never evidence of a valid access.
    if (len == Some(0) || cap == Some(0)) && index.is_none() {
        return Err(at
            .error("E104", "cannot index an empty array or buffer")
            .help("initialize at least one element before indexing"));
    }
    if let Some(i) = index {
        let reason = match (len, cap) {
            (Some(n), _) if i < 0 || i >= n => format!("index {i} is out of bounds for length {n}"),
            _ if i < 0 => format!("index {i} is negative"),
            (None, Some(c)) if i >= c => {
                format!("index {i} is out of bounds because the length cannot exceed capacity {c}")
            }
            _ => return Ok(()),
        };
        return Err(at
            .error("E104", reason)
            .help("use an index at least zero and less than the length"));
    }
    Ok(())
}

fn intersect<K: Ord>(
    known: &mut BTreeMap<K, Fact>,
    incoming: &BTreeMap<K, Fact>,
    limit: usize,
) -> bool {
    let mut changed = false;
    known.retain(|s, fact| {
        let other = incoming.get(s);
        if other == Some(fact) {
            return true;
        }
        if matches!(fact, Fact::ClosedChannel(_)) && matches!(other, Some(Fact::ClosedChannel(_))) {
            if !matches!(fact, Fact::ClosedChannel(None)) {
                *fact = Fact::ClosedChannel(None);
                changed = true;
            }
            return true;
        }
        // The value can agree across a join even when the calls differ.
        if let Some(n) = fact.integer() {
            if other.and_then(Fact::integer) == Some(n) {
                if !matches!(
                    fact,
                    Fact::SequenceResult {
                        call: ResultOrigin::Ambiguous,
                        ..
                    }
                ) {
                    *fact = Fact::SequenceResult {
                        value: n,
                        call: ResultOrigin::Ambiguous,
                    };
                    changed = true;
                }
                return true;
            }
        }
        if let (
            Fact::End {
                owner: a,
                capacity: x,
                offset: dx,
                saved: a_saved,
                ..
            },
            Some(Fact::End {
                owner: b,
                capacity: y,
                offset: dy,
                saved: b_saved,
                ..
            }),
        ) = (&mut *fact, other)
        {
            // Either incoming read site is an example of the same bound.
            if a == b && x == y && dx == dy {
                if a_saved.is_some() && a_saved != b_saved {
                    *a_saved = None;
                    changed = true;
                }
                return true;
            }
        }
        // One path may have lost the live bound while both paths still
        // agree on the saved integer used for an independent allocation.
        if let Some(value) = fact.scalar() {
            if other.and_then(Fact::scalar) == Some(value) {
                if !matches!(fact, Fact::Scalar(_)) {
                    *fact = Fact::Scalar(value);
                    changed = true;
                }
                return true;
            }
        }
        if let (
            Fact::Map { keys: a, source },
            Some(Fact::Map {
                keys: b,
                source: incoming,
            }),
        ) = (&mut *fact, other)
        {
            if source.is_some() && source != incoming {
                *source = None;
                changed = true;
            }
            let common = a.intersection(b);
            if **a != common {
                *a = Rc::new(common);
                changed = true;
            }
            return true;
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
            Fact::Buffer {
                contents,
                start,
                len,
                cap,
                source,
                cap_source,
                sizes,
            },
            Some(Fact::Buffer {
                contents: other_contents,
                start: other_start,
                len: other_len,
                cap: other_cap,
                source: other_source,
                cap_source: other_cap_source,
                sizes: other_sizes,
            }),
        ) = (fact, other)
        {
            // Length, its origin and capacity can agree independently.
            changed |= sizes.intersect(*other_sizes);
            if start.is_some() && start != other_start {
                *start = None;
                changed = true;
            }
            if contents.is_some() && contents != other_contents {
                let length = if len == other_len { *len } else { None };
                let common = contents
                    .as_ref()
                    .zip(other_contents.as_ref())
                    .and_then(|(a, b)| a.common_words(b, length, limit));
                if *contents != common {
                    *contents = common;
                    changed = true;
                }
            }
            if source.is_some() && source != other_source {
                *source = None;
                changed = true;
            }
            if cap_source.is_some() && cap_source != other_cap_source {
                *cap_source = None;
                changed = true;
            }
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

// Count uses that can affect the bounds analysis. Each temporary has a
// single definition and all its uses are later in instruction order. Retire
// it before a back edge, even when the loop evaluates the expression again.
fn last_uses(f: &Function, access: &[Vec<(Place, bool)>], loans: &[Option<Loan>]) -> Vec<usize> {
    let mut last = Vec::new();
    for (i, inst) in f.code.iter().enumerate() {
        let mut record = |operand| {
            if let Operand::Temp(t) = operand {
                if last.len() <= t {
                    last.resize(t + 1, 0);
                }
                last[t] = i;
            }
        };
        for (place, _) in &access[i] {
            // A reference captures the original index. Its use can follow
            // a branch that changed the local from which it was computed.
            if let Some(index) = element_place(f, *place, loans).index {
                record(index);
            }
        }
        match inst.op {
            Action::MapIter(_, _, index, _) => record(index),
            Action::MapBind(_, _, t) => record(Operand::Temp(t)),
            Action::MapLookup(_, _, _, ref key)
            | Action::MapTake(_, _, _, ref key)
            | Action::MapSet(_, ref key, _) => {
                if let MapKey::Transfer(x) | MapKey::Scalar(x) = key {
                    record(*x);
                }
                if let Action::MapSet(_, _, Some(x)) = inst.op {
                    record(x);
                }
            }
            Action::Bind(_, _, Some(t)) => record(Operand::Temp(t)),
            Action::TakeOwner(_, p) => record(p.index.unwrap()),
            Action::Slice(_, _, (x, _), (y, _))
            | Action::NewOwners(_, _, x, y)
            | Action::PushOwner(_, _, x, y)
            | Action::Make(_, _, x, y)
            | Action::Append(_, _, x, y)
            | Action::Compute(_, _, x, y, _) => {
                record(x);
                record(y);
            }
            Action::MakeChannel(_, x, _)
            | Action::CloseChannel(x)
            | Action::Send(x, ..)
            | Action::CheckByte(x)
            | Action::Bounds(x, _)
            | Action::Store(_, x)
            | Action::FloatCast(_, x, _, _)
            | Action::FloatNeg(_, x, _)
            | Action::ShiftCount(_, x)
            | Action::Convert(_, x, _, _) => record(x),
            Action::Select(_, ref choices, _) => {
                for choice in choices {
                    record(choice.handle);
                }
            }
            Action::Call(_, _, ref args) => {
                for arg in args {
                    if let Argument::Value(x, ..) = arg {
                        record(*x);
                    }
                }
            }
            _ => {}
        }
    }
    last
}

pub(super) fn check(
    f: &Function,
    access: &[Vec<(Place, bool)>],
    loans: &[Option<Loan>],
    results: &view_bounds::Results,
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
    let track_sizes = f.code.iter().any(|inst| {
        if let Action::Call(_, name, args) = &inst.op {
            return ByteOrder::appender(name).is_some()
                || varint::appender(name)
                || results
                    .get(name)
                    .and_then(|b| b.interval(args, inst.at))
                    .is_some();
        }
        matches!(
            inst.op,
            Action::Slice(..)
                | Action::Append(..)
                | Action::NewOwners(..)
                | Action::PushOwner(..)
                | Action::Make(_, _, Operand::Temp(_), _)
                | Action::Make(_, _, _, Operand::Temp(_))
        )
    });
    let last = last_uses(f, access, loans);
    let mut entries = BTreeMap::from([(0, (Locals::new(), Temps::new()))]);
    let mut pending = VecDeque::from([0]);
    // At a join keep only facts that all paths agree on. A loop can invalidate
    // the first trip's constants, so report errors only after convergence.
    while let Some(start) = pending.pop_front() {
        let mut state = State::entry(entries[&start].clone(), track_sizes);
        let mut end = start;
        while falls_through(end) {
            state.apply(f, end, loans, results);
            end += 1;
        }
        state
            .temps
            .retain(|&t, _| matches!(last.get(t), Some(&i) if i > end));
        for &succ in &next[end] {
            if let Some((locals, temps)) = entries.get_mut(&succ) {
                let locals_changed = intersect(locals, &state.locals, f.code.len());
                let temps_changed = intersect(temps, &state.temps, f.code.len());
                if !locals_changed && !temps_changed {
                    continue;
                }
            } else {
                entries.insert(succ, (state.locals.clone(), state.temps.clone()));
            }
            pending.push_back(succ);
        }
    }

    let mut state = State {
        track_sizes,
        ..State::default()
    };
    for (i, inst) in f.code.iter().enumerate() {
        if matches!(inst.op, Action::Label(_)) {
            state = State::entry(entries.remove(&i).unwrap_or_default(), track_sizes);
        }
        state.validate(f, i, &access[i], loans, results)?;
        state.apply(f, i, loans, results);
    }
    Ok(())
}
