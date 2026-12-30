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

// The empty pattern matches before each code point and at the end.
// On invalid UTF-8 consume only the failing byte and resume decoding.
fn boundaries(mut data: &[u8]) -> i64 {
    let mut count = 1;
    while !data.is_empty() {
        match std::str::from_utf8(data) {
            Ok(text) => return count + text.chars().count() as i64,
            Err(err) => {
                let (valid, rest) = data.split_at(err.valid_up_to());
                count += std::str::from_utf8(valid)
                    .expect("valid UTF-8 prefix")
                    .chars()
                    .count() as i64
                    + 1;
                data = &rest[1..];
            }
        }
    }
    count
}

fn advance(part: &[u8], prefix: &[usize], mut matched: usize, byte: u8) -> usize {
    while matched > 0 && part[matched] != byte {
        matched = prefix[matched - 1];
    }
    matched + usize::from(part[matched] == byte)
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
    fn repeated_prefixes_do_not_require_rescanning_the_input() {
        let mut data = vec![1; 200_000];
        let mut part = vec![1; 100_000];
        part.push(0);
        assert_eq!(Index.evaluate(&data, &part), -1);
        data.push(0);
        assert_eq!(LastIndex.evaluate(&data, &part), 100_000);
    }
}
