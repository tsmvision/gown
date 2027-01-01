//! Facts for the public encoding/binary varint operations. The number of
//! inspection steps is bounded even for a very large sparse destination.
use super::*;

pub(super) fn appender(name: &str) -> bool {
    matches!(name, "binary.AppendVarint" | "binary.AppendUvarint")
}

pub(super) fn writer(name: &str) -> bool {
    matches!(name, "binary.PutVarint" | "binary.PutUvarint")
}

// The MIR represents both signed and unsigned words as i64 bit patterns.
fn encode(name: &str, word: i64) -> impl Iterator<Item = i64> {
    let mut value = if name.ends_with("Varint") {
        ((word << 1) ^ (word >> 63)) as u64
    } else {
        word as u64
    };
    let mut more = true;
    std::iter::from_fn(move || {
        if !more {
            return None;
        }
        let low = (value & 127) as i64;
        value >>= 7;
        more = value != 0;
        Some(if more { low | 128 } else { low })
    })
}

fn decode(contents: &Contents, len: i64, signed: bool) -> Option<(i64, i64)> {
    let mut value = 0_u64;
    for i in 0..len.min(10) {
        let byte = contents.byte(i)?;
        if byte < 128 && i == 9 && byte > 1 {
            return Some((0, -10));
        }
        value |= u64::from(byte & 127) << (7 * i);
        if byte < 128 {
            let word = if signed {
                ((value >> 1) as i64) ^ -((value & 1) as i64)
            } else {
                value as i64
            };
            return Some((word, i + 1));
        }
    }
    // Ten continuation bytes need another input byte to report overflow.
    Some((0, if len > 10 { -11 } else { 0 }))
}

impl State {
    pub(super) fn varint_width(&self, name: &str, value: Operand) -> i64 {
        // Any value needs at least one byte. Never assume the maximum.
        self.number(value)
            .map_or(1, |x| encode(name, x).count() as i64)
    }

    pub(super) fn varint(
        &mut self,
        f: &Function,
        loans: &[Option<Loan>],
        i: usize,
        name: &str,
        args: &[Argument],
        out: &[(Temp, Ty)],
    ) -> bool {
        match (name, args, out) {
            (
                _,
                [Argument::Value(Operand::Temp(src), _, _), Argument::Value(x, _, _)],
                [(t, _)],
            ) if appender(name) => {
                if let Some(word) = self.number(*x) {
                    if let Some(fact) =
                        self.append_elements(*src, f.code[i].at, encode(name, word).map(Some))
                    {
                        self.save_result(*t, fact, i);
                    }
                }
            }
            (_, [Argument::Borrow(p, true, _), Argument::Value(x, _, _)], [(t, _)])
                if writer(name) =>
            {
                // An unknown value falls through to the normal invalidation of
                // storage passed by exclusive borrow.
                let Some(word) = self.number(*x) else { return false };
                let mut len = 0;
                for byte in encode(name, word) {
                    self.store_word(f, p.slot, Some(len), Some(byte), loans);
                    len += 1;
                }
                self.save_result(*t, Fact::Integer(len), i);
            }
            (
                "binary.Uvarint" | "binary.Varint",
                [Argument::Borrow(p, false, _)],
                [(t, _), (n, _)],
            ) => {
                let slot = extent_owner(f, p.slot, loans);
                if let (Some(len), Some(data)) = (self.buffer(slot).0, self.contents(slot)) {
                    if let Some((value, used)) = decode(data, len, name == "binary.Varint") {
                        self.save_result(*t, Fact::Integer(value), i);
                        self.save_result(*n, Fact::Integer(used), i);
                    }
                }
            }
            _ => return false,
        }
        true
    }
}
