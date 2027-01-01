//! Reuse the existing byte-search proofs for the independent owners
//! returned by Cut, CutLast and the prefix and suffix operations.
use super::*;

impl State {
    pub(super) fn cut(
        &mut self,
        f: &Function,
        loans: &[Option<Loan>],
        i: usize,
        name: &str,
        args: &[Argument],
        out: &[(Temp, Ty)],
    ) -> bool {
        let Some((package, op)) = name.split_once('.') else { return false };
        let [src, sep] = args else { return false };
        let last = match op {
            "Cut" | "CutPrefix" | "TrimPrefix" => false,
            "CutLast" | "CutSuffix" | "TrimSuffix" => true,
            _ => return false,
        };
        let search = match (package, last) {
            ("strings", false) => "strings.Index",
            ("strings", true) => "strings.LastIndex",
            ("bytes", false) => "bytes.Index",
            ("bytes", true) => "bytes.LastIndex",
            _ => return false,
        };
        let len = |input| self.dimensions(input, f, loans).and_then(|d| d.1);
        let (Some(n), Some(k)) = (len(src), len(sep)) else { return false };
        let Some(Fact::Integer(index)) = self.sequence_result(search, args, f.code[i].at, f, loans) else { return false };
        if !(0..=MAX_CAP).contains(&n)
            || !(0..=MAX_CAP).contains(&k)
            || index < -1
            || (index >= 0 && index > n - k)
        {
            return false;
        }
        let piece = |size| Fact::buffer(Some(size), (package == "bytes").then_some(size));
        match (op, out) {
            ("Cut" | "CutLast", [(before, _), (after, _), (ok, _)]) => {
                let hit = index >= 0;
                self.save_result(*before, piece(if hit { index } else { n }), i);
                self.save_result(*after, piece(if hit { n - index - k } else { 0 }), i);
                self.save_result(*ok, Fact::Integer(i64::from(hit)), i);
            }
            ("CutPrefix" | "CutSuffix" | "TrimPrefix" | "TrimSuffix", [(result, _), flag @ ..]) => {
                let hit = index >= 0 && index == if last { n - k } else { 0 };
                self.save_result(*result, piece(if hit { n - k } else { n }), i);
                if let [(ok, _)] = flag {
                    self.save_result(*ok, Fact::Integer(i64::from(hit)), i);
                }
            }
            _ => return false,
        }
        true
    }
}
