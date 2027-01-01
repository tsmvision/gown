// Copyright 2010 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/path/match.go, src/cmd/go/internal/load/pkg.go
// and src/cmd/vendor/golang.org/x/mod/module/module.go.
// See src/slices/LICENSE and PATENTS.

//! Checked slash-separated patterns passed to embedded file providers.

/// Check a single resolved name before joining it to a package directory.
pub fn valid_name(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with([' ', '.'])
        || [".git", ".hg", ".svn", ".bzr", ".codex", ".agents"]
            .iter()
            .any(|key| name.eq_ignore_ascii_case(key))
        || !name
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_alphabetic() || "!#$%&()+,-.=@[]^_{}~ ".contains(c))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
}

enum Token {
    Star,
    Any,
    Char(char),
    Class(bool, Vec<(char, char)>),
}

/// A pattern matches one name at a time. A star cannot cross a slash.
pub struct Component {
    literal: Option<String>,
    tokens: Vec<Token>,
}

impl Component {
    fn parse(text: &str) -> Option<Self> {
        let mut tokens = Vec::new();
        if !text.contains(['*', '?', '[']) {
            return valid_name(text).then_some(Self {
                literal: Some(text.to_owned()),
                tokens,
            });
        }
        if text.contains(['\\', ':', '\0']) {
            return None;
        }
        let mut input = text.chars().peekable();
        while let Some(c) = input.next() {
            tokens.push(match c {
                '?' => Token::Any,
                '*' => Token::Star,
                '[' => {
                    let negated = input.next_if_eq(&'^').is_some();
                    let mut ranges = Vec::new();
                    while input.next_if_eq(&']').is_none() {
                        let lo = input.next().filter(|c| *c != '-')?;
                        let hi = if input.next_if_eq(&'-').is_some() {
                            input.next().filter(|c| !matches!(c, '-' | ']'))?
                        } else {
                            lo
                        };
                        ranges.push((lo, hi));
                    }
                    if ranges.is_empty() {
                        return None;
                    }
                    Token::Class(negated, ranges)
                }
                _ => Token::Char(c),
            });
        }
        Some(Self {
            literal: None,
            tokens,
        })
    }

    /// A literal needs no directory listing.
    pub fn literal(&self) -> Option<&str> {
        self.literal.as_deref()
    }

    pub fn matches(&self, name: &str) -> bool {
        if let Some(literal) = self.literal() {
            return name == literal;
        }
        if name.contains('/') {
            return false;
        }
        // Keep only the most recent star and its next candidate suffix.
        // Retrying a chunk advances by a complete Unicode scalar.
        let mut retry = None;
        let mut pos = 0;
        let mut rest = name;
        while let Some(c) = rest.chars().next() {
            let matched = match self.tokens.get(pos) {
                Some(Token::Star) => {
                    pos += 1;
                    retry = Some((pos, rest));
                    continue;
                }
                Some(Token::Char(lit)) => c == *lit,
                Some(Token::Any) => true,
                Some(Token::Class(neg, ranges)) => {
                    ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *neg
                }
                None => false,
            };
            if matched {
                rest = &rest[c.len_utf8()..];
                pos += 1;
            } else if let Some((resume, previous)) = retry {
                let Some(next) = previous.chars().next() else { return false };
                rest = &previous[next.len_utf8()..];
                pos = resume;
                retry = Some((resume, rest));
            } else {
                return false;
            }
        }
        self.tokens[pos..].iter().all(|t| matches!(t, Token::Star))
    }
}

/// The compiler checks the entire expression before any provider lookup.
pub struct Pattern {
    pub components: Vec<Component>,
    pub include_hidden: bool,
    pub(crate) text: String,
}

impl Pattern {
    pub(crate) fn parse(pattern: &str) -> Option<Self> {
        let all = pattern.strip_prefix("all:");
        let glob = all.unwrap_or(pattern);
        let components = glob
            .split('/')
            .map(Component::parse)
            .collect::<Option<_>>()?;
        Some(Self {
            components,
            include_hidden: all.is_some(),
            text: pattern.to_owned(),
        })
    }

    pub fn literal(&self) -> Option<&str> {
        self.components
            .iter()
            .all(|c| c.literal().is_some())
            .then_some(self.text.strip_prefix("all:").unwrap_or(&self.text))
    }

    pub(crate) fn accepts(&self, name: &str) -> bool {
        let mut parts = name.split('/');
        for component in &self.components {
            let Some(part) = parts.next() else { return false };
            if !valid_name(part) || !component.matches(part) {
                return false;
            }
        }
        parts.all(|part| valid_name(part) && (self.include_hidden || !part.starts_with(['.', '_'])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_and_directory_matches() {
        for (pattern, name, expected) in [
            ("a*a*b", "aaab", true),
            ("*a*b", "ajbcz", false),
            ("*ab*ab", "abccabab", true),
            ("a**?", "aπ", true),
            ("*.txt", ".config.txt", true),
            ("[α-γA-Z]?", "βZ", true),
            ("[^0-9]?", "0a", false),
            ("[^0-9]?", "Aa", true),
            ("[z-a]", "a", false),
            ("doc/*.txt", "doc/a/b.txt", false),
            ("doc/*", "doc/.config", true),
            ("doc/*", "doc/src/_hidden", false),
            ("all:doc", "doc/src/_hidden", true),
            ("all:doc", "doc/.git/data", false),
            ("all:doc", "doc/../data", false),
            ("all:doc", "doc/.agents/private", false),
        ] {
            assert_eq!(
                Pattern::parse(pattern).unwrap().accepts(name),
                expected,
                "{pattern} {name}"
            );
        }
    }

    #[test]
    fn invalid_patterns_are_rejected_without_a_directory_walk() {
        for pattern in [
            "",
            ".",
            "../a",
            "/dir",
            "all:",
            "all:.",
            "all:all:dir",
            "dir//x",
            "x/",
            "a:",
            r"foo\bar",
            ".GIT/info",
            "con.txt",
            "aux",
            "a/COM4.ext",
            "lpt1",
            "a/..",
            "dir/[",
            "dir/[a-]",
            "[]",
            "[^]",
            "[-a]",
            "*[",
        ] {
            assert!(Pattern::parse(pattern).is_none(), "{pattern}");
        }
    }
}
