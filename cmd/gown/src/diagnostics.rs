// Copyright 2010 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted from Go 1.27.5 src/encoding/json/encode.go, appendString.
// See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
use super::Sources;
use std::fmt::Write;

pub(super) trait Locations {
    fn location(&self, at: gownc::Span) -> (&str, &str, gownc::Span);
}

impl Locations for Sources {
    fn location(&self, at: gownc::Span) -> (&str, &str, gownc::Span) {
        Sources::location(self, at)
    }
}

impl Locations for gownc::StandardSource {
    fn location(&self, at: gownc::Span) -> (&str, &str, gownc::Span) {
        gownc::StandardSource::location(self, at)
    }
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\0'..='\x1f' | '\u{2028}' | '\u{2029}' | '<' | '>' | '&' => {
                write!(out, "\\u{:04x}", ch as u32).unwrap()
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn point(file: &str, at: gownc::Span) -> String {
    format!(
        r#"{{"file":{},"line":{},"column":{}}}"#,
        quote(file),
        at.line,
        at.column
    )
}
pub(super) fn render(
    file: &str,
    error: &gownc::Diagnostic,
    files: Option<&dyn Locations>,
) -> String {
    let related = error
        .related
        .iter()
        .map(|(at, note)| {
            let (path, at) = if let Some(files) = files {
                let (path, _, at) = files.location(*at);
                (path, at)
            } else {
                (file, *at)
            };
            format!(
                r#"{{"span":{},"message":{}}}"#,
                point(path, at),
                quote(note)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let help = error
        .help
        .as_deref()
        .map(quote)
        .unwrap_or_else(|| "null".to_owned());
    format!(
        r#"{{"severity":"error","code":{},"message":{},"span":{},"related":[{}],"help":{}}}"#,
        quote(error.code),
        quote(&error.message),
        point(file, error.span),
        related,
        help
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_strings_preserve_text_and_escape_line_separators() {
        assert_eq!(
            super::quote("π \"\\\n\r\t\0&\u{2028}"),
            r#""π \"\\\n\r\t\u0000\u0026\u2028""#
        );
    }
}
