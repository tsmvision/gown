// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapt the parse-first pipeline in Go 1.27.5 src/go/format/format.go
// (Copyright 2012 The Go Authors) and linebreak in src/go/printer/nodes.go.
// See ../llvm/scheduler/LICENSE and PATENTS.
use super::*;

/// Format a package as an ordered set. Never return a partly formatted
/// package if one of its declarations is malformed.
pub fn format_files(files: &[&str]) -> Result<Vec<String>> {
    parse_files(files, true)?;
    let mut result = Vec::new();
    for source in files {
        let tokens = lexer::lex(source)?;
        let output = layout(source, &tokens);
        let after = lexer::lex(&output)?;
        if tokens
            .iter()
            .map(|t| &t.kind)
            .ne(after.iter().map(|t| &t.kind))
        {
            return Err(Span { line: 1, column: 1 }
                .error("E002", "formatting would change the token stream"));
        }
        result.push(output);
    }
    let text = result.iter().map(String::as_str).collect::<Vec<_>>();
    parse_files(&text, true)?;
    Ok(result)
}

fn blank(left: &str, right: &str, prefix: bool, in_type: bool) -> bool {
    if matches!(
        (left, right),
        ("-", "-") | ("+", "+") | ("&", "^") | ("<", "-") | ("&", "&") | ("/", "/")
    ) {
        return true;
    }
    if matches!(right, ")" | "]" | "," | ";" | "." | ":" | "++" | "--")
        || matches!(left, "(" | "[" | "." | "..." | "@" | "!")
    {
        return false;
    }
    if right == "(" {
        return matches!(
            left,
            "func"
                | "const"
                | "import"
                | "if"
                | "for"
                | "switch"
                | "return"
                | "case"
                | ":="
                | "="
                | "&&"
                | "||"
                | ","
                | ")"
        ) || is_op(left);
    }
    if right == "[" {
        return in_type
            || matches!(
                left,
                ":" | ")" | "," | "=" | ":=" | "return" | "mut" | "case" | "chan" | "type" | "|"
            );
    }
    if left == "]" {
        return matches!(right, "}" | "{" | "struct" | "interface" | "else") || is_op(right);
    }
    if matches!(left, "-" | "+" | "^" | "*" | "&" | "<-") && prefix {
        return false;
    }
    if left == "chan" && right == "<-" || left == "<-" && right == "chan" {
        return false;
    }
    if left == "{" && right == "}" {
        return false;
    }
    true
}
fn is_op(s: &str) -> bool {
    matches!(
        s,
        "+" | "-"
            | "*"
            | "/"
            | "%"
            | "^"
            | "&"
            | "|"
            | "&^"
            | "<<"
            | ">>"
            | "=="
            | "!="
            | "<"
            | ">"
            | "<="
            | ">="
            | "&&"
            | "||"
            | "<-"
            | "="
            | ":="
    )
}

fn layout(source: &str, tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut iter = tokens.iter().filter(|t| t.end != 0).peekable();
    let mut indent = 0usize;
    let mut pending = false;
    let mut braces = Vec::new();
    for (row, line) in source.lines().enumerate() {
        let mut pieces = Vec::new();
        let mut gaps = Vec::new();
        let mut tail = 0;
        while let Some(t) = iter.peek() {
            if t.at.line != row + 1 {
                break;
            }
            let t = iter.next().unwrap();
            gaps.push(t.at.column > tail + 1);
            pieces.push(&line[t.at.column - 1..t.end]);
            tail = t.end;
        }
        let comment = line[tail..].trim_start();
        if pieces.is_empty() && comment.is_empty() {
            pending = true;
            continue;
        }
        if pending && !out.is_empty() {
            out.push('\n')
        }
        pending = false;
        let less = matches!(
            pieces.first(),
            Some(&("}" | "]" | ")" | "case" | "default"))
        );
        out.push_str(&"\t".repeat(indent.saturating_sub(usize::from(less))));
        let mut left = "";
        let mut prefix = false;
        for (i, &piece) in pieces.iter().enumerate() {
            let before = if i > 1 { pieces[i - 2] } else { "" };
            let in_type = piece == "["
                && !matches!(left, "make" | "map" | "[" | "]" | "&" | "(")
                && (gaps[i] || before == "var" || pieces.get(i + 1) == Some(&"]"));
            let literal = piece == "{"
                && (matches!(
                    before,
                    ":=" | "=" | ":" | "]" | "return" | "," | "append" | "(" | "."
                ) || left == "]"
                    && pieces[..i]
                        .iter()
                        .any(|s| matches!(*s, ":=" | "=" | "return" | "(" | ",")))
                && !matches!(left, "struct" | "interface" | ")");
            let compact =
                literal || (matches!(left, "{") || piece == "}") && braces.last() == Some(&true);
            if piece == "{" {
                braces.push(literal)
            } else if piece == "}" {
                braces.pop();
            }
            let operator = matches!(piece, "+" | "-" | "*" | "&" | "^" | "<-");
            let unary = operator
                && (i == 0
                    || is_op(left)
                    || matches!(
                        left,
                        "return" | "(" | "[" | "," | ":" | "!" | ";" | "{" | "case" | "go"
                    )
                    || (piece == "&" && (matches!(before, "(" | ",") || left == ")")));
            let spread = piece == "..." && pieces.get(i + 1) == Some(&")");
            if i > 0 && !compact && !spread && blank(left, piece, prefix, in_type) {
                out.push(' ')
            }
            out.push_str(piece);
            match piece {
                "{" | "(" | "[" => indent += 1,
                "}" | ")" | "]" => indent = indent.saturating_sub(1),
                _ => (),
            }
            left = piece;
            prefix = unary;
        }
        if !comment.is_empty() {
            if !pieces.is_empty() {
                out.push(' ')
            }
            out.push_str(comment);
        }
        out.push('\n');
    }
    out
}
