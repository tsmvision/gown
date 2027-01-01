// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Compound tokens follow go1.0.1 src/pkg/go/scanner/scanner.go.
// The decimal part of scanNumber follows Go 1.27.5 src/go/scanner/scanner.go.
// Newlines and separators adapt nlsemi, digits and invalidSep from
// src/cmd/compile/internal/syntax/scanner.go (Copyright 2016 The Go Authors).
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
    match tokens.last().map(|t| &t.kind) {
        // Keywords share the identifier token. Only break, continue,
        // fallthrough and return end a line like an ordinary name.
        Some(Kind::Id(word)) => !matches!(
            word.as_str(),
            "case"
                | "chan"
                | "const"
                | "default"
                | "defer"
                | "else"
                | "for"
                | "func"
                | "go"
                | "goto"
                | "if"
                | "import"
                | "interface"
                | "map"
                | "package"
                | "range"
                | "select"
                | "struct"
                | "switch"
                | "type"
                | "var"
                | "mut"
                | "extern"
                | "export"
                | "unsafe"
        ),
        Some(
            Kind::Int(_)
            | Kind::Real(_)
            | Kind::Str(_)
            | Kind::Tag(_)
            | Kind::Sym(")" | "]" | "}" | "++" | "--"),
        ) => true,
        _ => false,
    }
}

// A fraction and an exponent each begin a new run of digits. Do not
// discard separators until the original byte positions have been checked.
fn digits(bytes: &[u8], start: usize, line: usize) -> Result<usize> {
    let mut i = start;
    while let Some(&c) = bytes.get(i) {
        if c == b'_' {
            if i == start || !matches!(bytes.get(i + 1), Some(d) if d.is_ascii_digit()) {
                return Err(Span {
                    line,
                    column: i + 1,
                }
                .error("E001", "a numeric separator must be between decimal digits")
                .help("put a single underscore between two digits or remove it"));
            }
        } else if !c.is_ascii_digit() {
            break;
        }
        i += 1;
    }
    Ok(i)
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
                    i = digits(bytes, i, at.line)?;
                    let mut float = false;
                    if bytes.get(i) == Some(&b'.') && !line[i..].starts_with("...") {
                        float = true;
                        i = digits(bytes, i + 1, at.line)?;
                    }
                    if matches!(bytes.get(i), Some(b'e' | b'E')) {
                        float = true;
                        i += 1;
                        if matches!(bytes.get(i), Some(b'+' | b'-')) {
                            i += 1;
                        }
                        let first = i;
                        i = digits(bytes, i, at.line)?;
                        if first == i {
                            return Err(pos(i).error("E001", "exponent has no digits"));
                        }
                    }
                    let text = &line[start..i];
                    let normalized;
                    let value = if text.contains('_') {
                        normalized = text.replace('_', "");
                        normalized.as_str()
                    } else {
                        text
                    };
                    if float {
                        Kind::Real(value.into())
                    } else {
                        Kind::Int(
                            value.parse().map_err(|_| {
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

#[cfg(test)]
mod tests {
    use super::*;

    // Adapted from Go 1.27.5 src/cmd/compile/internal/syntax/scanner_test.go
    // (Copyright 2016 The Go Authors, see ../llvm/scheduler/LICENSE).
    #[test]
    fn newline_and_eof_depend_on_the_last_token() {
        for (group, expected) in [
            ("break continue fallthrough return _ a int 1_000 1_000.000_1 ) ] } ++ --", true),
            ("case chan const default defer else for func go goto if import interface map package range select struct switch type var mut extern export unsafe", false),
            ("+ - * / % & &^ << >> := = <- && || ... . ( [ { , :", false),
        ] {
            for word in group.split_whitespace() {
                for suffix in ["", "\n", "\r\n", " // comment\r\n\n"] {
                    let src = format!("{word}{suffix}");
                    let tokens = lex(&src).unwrap();
                    assert_eq!(matches!(tokens[1].kind, Kind::Sym(";")), expected, "{src:?}");
                    assert_eq!(tokens.len(), if expected { 3 } else { 2 });
                }
            }
        }
    }
}
