//! Check even a discarded edit. Save only dimensions guaranteed by the
//! implementation, including when a predicate or bound is unknown.
use super::*;

impl State {
    fn moved_extent(&self, arg: &Argument) -> (Option<i64>, Option<i64>) {
        if let Argument::Value(Operand::Temp(t), _, _) = arg {
            if let Some(Fact::Buffer { len, cap, .. }) = self.temps.get(t) {
                return (*len, *cap);
            }
        }
        (None, None)
    }

    pub(super) fn slice_edit(
        &self,
        name: &str,
        args: &[Argument],
        f: &Function,
        loans: &[Option<Loan>],
        at: Span,
    ) -> Result<Option<Fact>> {
        let Some(op) = name.strip_prefix("slices.") else { return Ok(None) };
        let Some((src, rest)) = args.split_first() else { return Ok(None) };
        let (len, cap) = self.moved_extent(src);
        let limit = len.or(cap).unwrap_or(MAX_CAP);
        let index = |arg: &Argument| -> Result<Option<i64>> {
            let Argument::Value(x, _, pos) = arg else { return Ok(None) };
            let n = self.number(*x);
            if let Some(bad) = n.filter(|v| !(0..=limit).contains(v)) {
                let d = pos
                    .error("E104", format!("{name} index {bad} is outside 0..={limit}"))
                    .help("use an index between zero and the input length, inclusive");
                return Err(self.explain(f, *x, d));
            }
            Ok(n)
        };
        let checked = |size: i128, pos: Span| -> Result<i64> {
            if !(0..=i128::from(MAX_CAP)).contains(&size) {
                return Err(pos
                    .error(
                        "E105",
                        format!("{name} requires {size} elements, outside 0..={MAX_CAP}"),
                    )
                    .help("reduce the count or use a smaller input"));
            }
            Ok(size as i64)
        };
        let fact = match (op, rest) {
            ("Clip", []) => Fact::buffer(len, len),
            ("Compact", []) | ("CompactFunc", [_]) | ("DeleteFunc", [_]) => {
                let single = i64::from(op != "DeleteFunc");
                Fact::buffer(len.filter(|&n| n <= single), cap)
            }
            ("Repeat" | "Grow", [Argument::Value(x, _, pos)]) => {
                let count = self.number(*x);
                if let Some(n) = count.filter(|&n| n < 0) {
                    let d = pos
                        .error(
                            "E105",
                            format!("{name} requires a nonnegative count, got {n}"),
                        )
                        .help("use zero or a positive count");
                    return Err(self.explain(f, *x, d));
                }
                if op == "Repeat" {
                    let width = self.dimensions(src, f, loans).and_then(|d| d.1);
                    let size = match (width, count) {
                        (Some(0), _) | (_, Some(0)) => Some(0),
                        (Some(n), Some(k)) => Some(checked(i128::from(n) * i128::from(k), *pos)?),
                        _ => None,
                    };
                    Fact::buffer(size, size)
                } else {
                    let capacity = match count {
                        Some(0) => cap,
                        Some(k) => {
                            let required =
                                checked(i128::from(len.unwrap_or(0)) + i128::from(k), *pos)?;
                            len.and(cap).map(|c| c.max(required))
                        }
                        None => None,
                    };
                    Fact::buffer(len, capacity)
                }
            }
            ("Insert", [i, _]) | ("Delete", [i, _]) | ("Replace", [i, _, _]) => {
                let start = index(i)?;
                let removed = if op == "Insert" {
                    Some(0)
                } else {
                    let end = index(&rest[1])?;
                    if let (Some(a), Some(b)) = (start, end) {
                        if a > b {
                            return Err(at
                                .error("E104", format!("{name} start {a} exceeds end {b}"))
                                .help("use an ordered half-open range within the input"));
                        }
                        Some(b - a)
                    } else {
                        None
                    }
                };
                let added = if op == "Delete" {
                    Some(0)
                } else {
                    self.moved_extent(&rest[rest.len() - 1]).0
                };
                let size = match (len, removed, added) {
                    (Some(n), Some(drop), Some(add)) => Some(checked(
                        i128::from(n) - i128::from(drop) + i128::from(add),
                        at,
                    )?),
                    _ => None,
                };
                let capacity = if added == Some(0) {
                    cap
                } else {
                    cap.zip(size).map(|(c, n)| c.max(n))
                };
                Fact::buffer(size, capacity)
            }
            ("Concat", []) if len == Some(0) => Fact::buffer(Some(0), Some(0)),
            _ => return Ok(None),
        };
        Ok(Some(fact))
    }
}
