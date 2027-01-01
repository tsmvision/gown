//! Track unread byte counts and the result of each direct buffer operation.
//! Calls through an arbitrary interface still invalidate the receiver.
use super::*;

pub(super) fn is_builder(f: &Function, ty: Ty) -> bool {
    matches!(ty.record_id(), Some(id) if f.record_fields[id].string_builder)
}

pub(super) fn builder_method<'a>(
    f: &Function,
    name: &'a str,
    args: &[Argument],
) -> Option<&'a str> {
    let (id, method) = name.strip_prefix("method.")?.split_once('.')?;
    let Argument::Borrow(p, _, _) = args.first()? else { return None };
    let ty = f.locals[p.slot].ty;
    (p.index.is_none() && is_builder(f, ty) && id.parse::<usize>().ok() == ty.record_id())
        .then_some(method)
}

impl State {
    pub(super) fn byte_buffer(
        &mut self,
        f: &Function,
        loans: &[Option<Loan>],
        i: usize,
        name: &str,
        args: &[Argument],
        out: &[(Temp, Ty)],
    ) -> bool {
        if matches!(name, "bytes.NewBuffer" | "bytes.NewBufferString") {
            let result = match &args[0] {
                Argument::Value(x, _, _) => match self.operand_fact(*x) {
                    Some(Fact::Buffer {
                        len, cap, contents, ..
                    }) => {
                        let mut fresh = Fact::buffer(len, cap);
                        if let Fact::Buffer {
                            contents: bytes, ..
                        } = &mut fresh
                        {
                            *bytes = contents;
                        }
                        fresh
                    }
                    _ => Fact::buffer(None, None),
                },
                Argument::StaticString(text) => Fact::literal(text.as_bytes(), false, f.code[i].at),
                text => {
                    let len = self.dimensions(text, f, loans).and_then(|d| d.1);
                    Fact::buffer(len, len)
                }
            };
            self.save_result(out[0].0, result, i);
            return true;
        }
        let builder = builder_method(f, name, args);
        let Some(method) = builder.or_else(|| name.strip_prefix("bytes.Buffer.")) else { return false };
        let Some(Argument::Borrow(recv, write, _)) = args.first() else { return false };
        let slot = extent_owner(f, recv.slot, loans);
        let (len, cap) = self.buffer(slot);
        if !*write {
            if method == "String" {
                self.save_result(out[0].0, Fact::buffer(len, None), i);
                return true;
            }
            if method == "Cap" && builder.is_some() {
                if let Some(n) = cap {
                    self.save_result(out[0].0, Fact::Integer(n), i);
                }
                return true;
            }
            if method != "Len" {
                return false;
            }
            if let Some(n) = len {
                self.save_result(out[0].0, Fact::Integer(n), i);
            }
            return true;
        }

        let (size, capacity) = match (method, args.get(1)) {
            ("Reset", _) if builder.is_some() => (Some(0), Some(0)),
            ("Reset", _) => (Some(0), cap),
            ("Grow", Some(Argument::Value(n, _, _))) if builder.is_some() => {
                let capacity = match (len, cap, self.number(*n)) {
                    (Some(size), Some(c), Some(n)) if n >= 0 && n <= MAX_CAP - size => {
                        Some(if n <= c - size {
                            c
                        } else if c <= (MAX_CAP - n) / 2 {
                            2 * c + n
                        } else {
                            size + n
                        })
                    }
                    _ => None,
                };
                (len, capacity)
            }
            ("Truncate", Some(Argument::Value(x, _, _))) => (self.number(*x), cap),
            ("WriteRune", Some(Argument::Value(x, _, _))) => {
                let width = self.number(*x).map(|r| match r {
                    ..=-1 if builder.is_some() => 3,
                    ..=127 => 1,
                    128..=2047 => 2,
                    65536..=1114111 => 4,
                    _ => 3,
                });
                if let Some(n) = width {
                    self.save_result(out[0].0, Fact::Integer(n), i);
                }
                (len.zip(width).and_then(|(n, w)| n.checked_add(w)), None)
            }
            ("WriteByte", _) => (len.and_then(|n| n.checked_add(1)), None),
            ("Write" | "WriteString", Some(arg)) => {
                let add = self.dimensions(arg, f, loans).and_then(|d| d.1);
                if let Some(n) = add {
                    self.save_result(out[0].0, Fact::Integer(n), i);
                }
                (len.zip(add).and_then(|(n, m)| n.checked_add(m)), None)
            }
            ("ReadByte", _) => (len.map(|n| (n - 1).max(0)), None),
            ("Next" | "Read", Some(arg)) => {
                let requested = match arg {
                    Argument::Value(n, _, _) => self.number(*n),
                    Argument::Borrow(dst, true, _) => {
                        let dest = extent_owner(f, dst.slot, loans);
                        self.forget_contents(dst.slot, loans);
                        self.buffer(dest).0
                    }
                    _ => None,
                };
                let count = match (requested, len) {
                    (Some(0), _) | (_, Some(0)) => Some(0),
                    (Some(n), Some(m)) if n >= 0 => Some(n.min(m)),
                    _ => None,
                };
                if method == "Next" {
                    // The prefix and the advanced receiver have distinct lengths.
                    self.save_result(out[0].0, Fact::buffer(count, cap), i);
                } else if let Some(n) = count {
                    self.save_result(out[0].0, Fact::Integer(n), i);
                }
                (len.zip(count).map(|(n, used)| n - used), None)
            }
            _ => return false,
        };
        let mut result = Fact::buffer(size, capacity);
        match (method, len, args.get(1)) {
            ("Grow" | "Truncate", _, _) => {
                if let Fact::Buffer { contents, .. } = &mut result {
                    *contents = self.contents(slot).cloned();
                }
            }
            ("WriteByte", Some(0), Some(Argument::Value(x, _, _))) => {
                if let Some(v) = self.number(*x).and_then(|n| u8::try_from(n).ok()) {
                    result = Fact::literal(&[v], false, f.code[i].at);
                    if let Fact::Buffer { cap, .. } = &mut result {
                        *cap = None;
                    }
                }
            }
            _ => {}
        }
        self.forget_extent(slot);
        self.locals.insert(slot, result);
        true
    }
}
