// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Compound tokens follow go1.0.1 src/pkg/go/scanner/scanner.go.
// The decimal part of scanNumber follows Go 1.27.5 src/go/scanner/scanner.go.
// See ../llvm/scheduler/LICENSE and ../llvm/scheduler/PATENTS.
use crate::{Result, Span};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Id(String),
    Int(u64),
    Real(String),
    Str(String),
    Tag(String),
    Sym(&'static str),
    End,
}
#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) at: Span,
    pub(crate) end: usize, // byte offset after the spelling, zero for inserted tokens
}

fn terminates(tokens: &[Token]) -> bool {
    matches!(
        tokens.last().map(|t| &t.kind),
        Some(
            Kind::Id(_)
                | Kind::Int(_)
                | Kind::Real(_)
                | Kind::Str(_)
                | Kind::Tag(_)
                | Kind::Sym(")" | "]" | "}" | "++" | "--")
        )
    )
}
pub(crate) fn lex(s: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    for (row, line) in s.lines().enumerate() {
        let bytes = line.as_bytes();
        let mut i = 0;
        let pos = |i| Span {
            line: row + 1,
            column: i + 1,
        };
        while i < bytes.len() {
            let start = i;
            let at = pos(i);
            if bytes[i].is_ascii_whitespace() {
                i += 1;
                continue;
            }
            if line[i..].starts_with("//") {
                break;
            }
            let kind = match bytes[i] {
                c if c.is_ascii_digit()
                    || (c == b'.' && matches!(bytes.get(i+1),Some(v) if v.is_ascii_digit())) =>
                {
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                    let mut float = false;
                    if bytes.get(i) == Some(&b'.') && !line[i..].starts_with("...") {
                        float = true;
                        i += 1;
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    if matches!(bytes.get(i), Some(b'e' | b'E')) {
                        float = true;
                        i += 1;
                        if matches!(bytes.get(i), Some(b'+' | b'-')) {
                            i += 1;
                        }
                        let digits = i;
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                        if digits == i {
                            return Err(pos(i).error("E001", "exponent has no digits"));
                        }
                    }
                    if float {
                        Kind::Real(line[start..i].into())
                    } else {
                        Kind::Int(
                            line[start..i].parse().map_err(|_| {
                                at.error("E001", "integer is outside the 64-bit range")
                            })?,
                        )
                    }
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    {
                        i += 1
                    }
                    Kind::Id(line[start..i].into())
                }
                b'`' => {
                    i += 1;
                    let n = line[i..]
                        .find('`')
                        .ok_or_else(|| at.error("E001", "unterminated field tag"))?;
                    i += n + 1;
                    Kind::Tag(line[start + 1..i - 1].into())
                }
                b'"' => {
                    i += 1;
                    let mut value = String::new();
                    while i < bytes.len() && bytes[i] != b'"' {
                        if bytes[i] == b'\\' {
                            i += 1;
                            let c = match bytes.get(i) {
                                Some(b'n') => '\n',
                                Some(b't') => '\t',
                                Some(b'r') => '\r',
                                Some(b'"') => '"',
                                Some(b'\\') => '\\',
                                _ => return Err(pos(i).error("E001", "unknown escape sequence")),
                            };
                            value.push(c);
                            i += 1;
                        } else {
                            let c = line[i..].chars().next().unwrap();
                            if c == '\0' {
                                return Err(pos(i).error("E001", "embedded NUL is not supported"));
                            }
                            value.push(c);
                            i += c.len_utf8();
                        }
                    }
                    if i == bytes.len() {
                        return Err(at.error("E001", "unterminated string"));
                    }
                    i += 1;
                    Kind::Str(value)
                }
                _ => {
                    let sym = [
                        "...", "<<=", ">>=", "&^=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
                        ":=", "++", "--", "&&", "||", "==", "!=", "<=", ">=", "<-", "<<", ">>",
                        "&^", "<", ">", "(", ")", "[", "]", "{", "}", ";", "=", ",", ".", ":", "+",
                        "-", "*", "/", "%", "&", "!", "@", "|", "^",
                    ]
                    .into_iter()
                    .find(|sym| line[i..].starts_with(sym))
                    .ok_or_else(|| at.error("E001", "unsupported token"))?;
                    i += sym.len();
                    Kind::Sym(sym)
                }
            };
            tokens.push(Token { kind, at, end: i });
        }
        if terminates(&tokens) {
            tokens.push(Token {
                kind: Kind::Sym(";"),
                at: pos(bytes.len()),
                end: 0,
            });
        }
    }
    tokens.push(Token {
        kind: Kind::End,
        end: 0,
        at: Span {
            line: s.lines().count() + 1,
            column: 1,
        },
    });
    Ok(tokens)
}
