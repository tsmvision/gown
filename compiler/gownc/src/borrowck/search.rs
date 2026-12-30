//! Evaluate calls to the bundled sequence packages on known byte ranges.
#[derive(Clone, Copy)]
pub(super) enum Operation {
    Index,
    LastIndex,
}

impl Operation {
    pub(super) fn resolve(name: &str) -> Option<Self> {
        match name {
            "bytes.Index" | "strings.Index" => Some(Self::Index),
            "bytes.LastIndex" | "strings.LastIndex" => Some(Self::LastIndex),
            _ => None,
        }
    }

    pub(super) fn evaluate(self, data: &[u8], part: &[u8]) -> i64 {
        if part.is_empty() {
            return match self {
                Self::Index => 0,
                Self::LastIndex => data.len() as i64,
            };
        }
        if data.len() < part.len() {
            return -1;
        }

        // KMP keeps repeated prefixes linear even for large literal inputs.
        let mut prefix = vec![0; part.len()];
        for i in 1..part.len() {
            prefix[i] = advance(part, &prefix, prefix[i - 1], part[i]);
        }
        let mut result = -1;
        let mut matched = 0;
        for (i, &byte) in data.iter().enumerate() {
            matched = advance(part, &prefix, matched, byte);
            if matched == part.len() {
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
                let mut hits = (0..=data.len()).filter(|&i| data[i..].starts_with(part));
                let first = hits.clone().next().map_or(-1, |i| i as i64);
                let last = hits.next_back().map_or(-1, |i| i as i64);
                assert_eq!(Index.evaluate(data, part), first, "{data:?} {part:?}");
                assert_eq!(LastIndex.evaluate(data, part), last, "{data:?} {part:?}");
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
