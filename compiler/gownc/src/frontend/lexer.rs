use crate::{Result, Span};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Id(String),
    Int(i64),
    Str(String),
    Tag(String),
    Sym(&'static str),
    End,
}
#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub(crate) kind: Kind,
    pub(crate) at: Span,
}

fn terminates(tokens: &[Token]) -> bool {
    matches!(
        tokens.last().map(|t| &t.kind),
        Some(
            Kind::Id(_)
                | Kind::Int(_)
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
                b'0'..=b'9' => {
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1
                    }
                    Kind::Int(
                        line[start..i].parse().map_err(|_| {
                            at.error("E001", "integer is outside signed 64-bit range")
                        })?,
                    )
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
            tokens.push(Token { kind, at });
        }
        if terminates(&tokens) {
            tokens.push(Token {
                kind: Kind::Sym(";"),
                at: pos(bytes.len()),
            });
        }
    }
    tokens.push(Token {
        kind: Kind::End,
        at: Span {
            line: s.lines().count() + 1,
            column: 1,
        },
    });
    Ok(tokens)
}
