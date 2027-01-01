//! Evaluate calls to the bundled sequence packages on known byte ranges.
#[derive(Clone, Copy)]
pub(super) enum Operation {
    Index,
    LastIndex,
    Count,
    Compare,
}

impl Operation {
    pub(super) fn resolve(name: &str) -> Option<Self> {
        match name {
            "bytes.Index" | "strings.Index" => Some(Self::Index),
            "bytes.LastIndex" | "strings.LastIndex" => Some(Self::LastIndex),
            "bytes.Count" | "strings.Count" => Some(Self::Count),
            "bytes.Compare" | "strings.Compare" => Some(Self::Compare),
            _ => None,
        }
    }

    pub(super) fn evaluate(self, data: &[u8], part: &[u8]) -> i64 {
        if matches!(self, Self::Compare) {
            return data.cmp(part) as i64;
        }
        let count = matches!(self, Self::Count);
        if part.is_empty() {
            return if count {
                boundaries(data)
            } else if matches!(self, Self::LastIndex) {
                data.len() as i64
            } else {
                0
            };
        }
        let mut result = if count { 0 } else { -1 };
        if data.len() < part.len() {
            return result;
        }

        // KMP keeps repeated prefixes linear even for large literal inputs.
        let mut prefix = vec![0; part.len()];
        for i in 1..part.len() {
            prefix[i] = advance(part, &prefix, prefix[i - 1], part[i]);
        }
        let mut matched = 0;
        for (i, &byte) in data.iter().enumerate() {
            matched = advance(part, &prefix, matched, byte);
            if matched == part.len() {
                if count {
                    // Counting consumes the whole match.
                    result += 1;
                    matched = 0;
                    continue;
                }
                result = (i + 1 - matched) as i64;
                if matches!(self, Self::Index) {
                    break;
                }
                // The next match may overlap this one.
                matched = prefix[matched - 1];
            }
        }
        result
    }
}

// Match the scalar bounds of go1.27.5 unicode/utf8.DecodeRune.
// An overlong, invalid or incomplete encoding consumes only its lead byte.
fn boundaries(mut data: &[u8]) -> i64 {
    let mut count = 1;
    while !data.is_empty() {
        let width = match data {
            [0xc2..=0xdf, 0x80..=0xbf, ..] => 2,
            [0xe0, 0xa0..=0xbf, 0x80..=0xbf, ..]
            | [0xe1..=0xec | 0xee..=0xef, 0x80..=0xbf, 0x80..=0xbf, ..]
            | [0xed, 0x80..=0x9f, 0x80..=0xbf, ..] => 3,
            [0xf0, 0x90..=0xbf, 0x80..=0xbf, 0x80..=0xbf, ..]
            | [0xf1..=0xf3, 0x80..=0xbf, 0x80..=0xbf, 0x80..=0xbf, ..]
            | [0xf4, 0x80..=0x8f, 0x80..=0xbf, 0x80..=0xbf, ..] => 4,
            _ => 1,
        };
        count += 1;
        data = &data[width..];
    }
    count
}

fn advance(part: &[u8], prefix: &[usize], mut matched: usize, byte: u8) -> usize {
    while matched > 0 && part[matched] != byte {
        matched = prefix[matched - 1];
    }
    matched + usize::from(part[matched] == byte)
}

// Keep an unknown-length zero fill distinct from an unknown sequence.
// Only actual literals are ever passed to the ordinary pattern scan.
#[derive(Clone, Copy)]
pub(super) enum Input<'a> {
    Bytes(&'a [u8]),
    Zeroes(Option<i64>),
}

impl Input<'_> {
    pub(super) fn single(self) -> Option<u8> {
        match self {
            Self::Bytes([value]) => Some(*value),
            Self::Zeroes(Some(1)) => Some(0),
            _ => None,
        }
    }

    pub(super) fn find_byte(self, direction: super::ByteSearch, needle: Option<u8>) -> Option<i64> {
        use super::ByteSearch::*;
        match self {
            Self::Zeroes(Some(0)) | Self::Bytes([]) => Some(-1),
            Self::Zeroes(len) => {
                if needle? != 0 {
                    return Some(-1);
                }
                let n = len?;
                Some(match direction {
                    First => 0,
                    Last => n - 1,
                })
            }
            Self::Bytes(bytes) => {
                let needle = needle?;
                let hit = match direction {
                    First => bytes.iter().position(|&b| b == needle),
                    Last => bytes.iter().rposition(|&b| b == needle),
                };
                Some(hit.map_or(-1, |i| i as i64))
            }
        }
    }
}

impl Operation {
    pub(super) fn known(self, data: Input<'_>, part: Input<'_>) -> Option<i64> {
        use Input::*;
        match (data, part) {
            (Bytes(a), Bytes(b)) => Some(self.evaluate(a, b)),
            (Zeroes(a), Zeroes(b)) => self.zero_runs(a, b),
            (Zeroes(n), Bytes(bytes)) => {
                if bytes.iter().any(|&b| b != 0) {
                    // Every all-zero prefix sorts before the first nonzero byte.
                    Some(if matches!(self, Self::Count) { 0 } else { -1 })
                } else {
                    self.zero_runs(n, Some(bytes.len() as i64))
                }
            }
            (Bytes(bytes), Zeroes(m)) => {
                if matches!(self, Self::Compare) {
                    return Self::Compare.known(Zeroes(m), Bytes(bytes)).map(|x| -x);
                }
                let size = m?;
                if size == 0 {
                    return Some(self.evaluate(bytes, b""));
                }
                let mut run = 0_i64;
                let mut result = if matches!(self, Self::Count) { 0 } else { -1 };
                for (i, &byte) in bytes.iter().enumerate() {
                    if byte != 0 {
                        run = 0;
                        continue;
                    }
                    run += 1;
                    if run >= size {
                        if matches!(self, Self::Count) {
                            result += 1;
                            run = 0;
                        } else {
                            result = i as i64 + 1 - size;
                            if matches!(self, Self::Index) {
                                break;
                            }
                        }
                    }
                }
                Some(result)
            }
        }
    }

    fn zero_runs(self, data: Option<i64>, part: Option<i64>) -> Option<i64> {
        let (n, m) = (data?, part?);
        Some(match self {
            Self::Compare => n.cmp(&m) as i64,
            Self::Count if m == 0 => n.checked_add(1)?,
            Self::Count => n.checked_div(m)?,
            _ if m > n => -1,
            Self::Index => 0,
            Self::LastIndex => n.checked_sub(m)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Operation::*;

    #[test]
    fn all_binary_words_of_length_at_most_seven_match_a_window_scan() {
        let words: Vec<Vec<u8>> = (0..=7)
            .flat_map(|n| {
                (0..1 << n).map(move |x| {
                    (0..n)
                        .map(|i| if x & (1 << i) == 0 { 0 } else { 255 })
                        .collect()
                })
            })
            .collect();
        for data in &words {
            for part in &words {
                let mut next = 0;
                let mut count = 0;
                for i in 0..=data.len() {
                    if i >= next && data[i..].starts_with(part) {
                        count += 1;
                        next = i + part.len();
                    }
                }
                assert_eq!(Count.evaluate(data, part), count, "{data:?} {part:?}");
                let order = i64::from(data > part) - i64::from(data < part);
                assert_eq!(Compare.evaluate(data, part), order, "{data:?} {part:?}");
                let mut hits = (0..=data.len()).filter(|&i| data[i..].starts_with(part));
                let first = hits.clone().next().map_or(-1, |i| i as i64);
                let last = hits.next_back().map_or(-1, |i| i as i64);
                assert_eq!(Index.evaluate(data, part), first, "{data:?} {part:?}");
                assert_eq!(LastIndex.evaluate(data, part), last, "{data:?} {part:?}");
            }
        }
    }

    #[test]
    fn count_boundaries_resume_after_each_invalid_byte() {
        for (data, expected) in [
            ("λ猫🦀".as_bytes(), 4),
            (&[0, 0xc2, 0x80, 0xff], 4),
            (&[0xe0, 0xa0, 0xc2, 0x80], 4),
            (&[0xf0, 0x90, 0x80], 4),
            (&[0xf4, 0x8f, 0xbf, 0xbf], 2),
            (&[0xf4, 0x90, 0x80, 0x80], 5),
            (&[0xf7, 0xbf, 0xbf, 0xbf], 5),
            (&[0xf8, 0x90, 0x80, 0x80], 5),
            (&[0xf0, 0x8f, 0x80, 0x80], 5),
            (&[0xed, 0x9f, 0xbf], 2),
            (&[0xed, 0xa0, 0x80], 4),
            (&[0xc1, 0xbf], 3),
        ] {
            assert_eq!(Count.evaluate(data, b""), expected, "{data:?}");
        }
        for first in 0..=255_u8 {
            for second in 0..=255_u8 {
                let expected = if (194..=223).contains(&first) && (128..=191).contains(&second) {
                    2
                } else {
                    3
                };
                assert_eq!(Count.evaluate(&[first, second], b""), expected);
            }
        }
    }

    #[test]
    fn uniform_storage_matches_literal_search_in_both_positions() {
        use super::Input::*;
        for n in 0..=7 {
            for bits in 0..1 << n {
                let input: Vec<u8> = (0..n)
                    .map(|i| if bits & (1 << i) == 0 { 0 } else { 255 })
                    .collect();
                for size in 0..=9 {
                    let literal = vec![0; size];
                    let zero = Zeroes(Some(size as i64));
                    let bytes = Bytes(&input);
                    for op in [Index, LastIndex, Count, Compare] {
                        assert_eq!(op.known(bytes, zero), Some(op.evaluate(&input, &literal)));
                        assert_eq!(op.known(zero, bytes), Some(op.evaluate(&literal, &input)));
                        if bits == 0 {
                            assert_eq!(
                                op.known(Zeroes(Some(n as i64)), zero),
                                Some(op.evaluate(&input, &literal))
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn repeated_prefixes_do_not_require_rescanning_the_input() {
        let mut data = vec![1; 200_000];
        let mut part = vec![1; 100_000];
        part.push(0);
        assert_eq!(Index.evaluate(&data, &part), -1);
        data.push(0);
        assert_eq!(LastIndex.evaluate(&data, &part), 100_000);
    }
}
