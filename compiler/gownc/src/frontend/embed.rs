// Copyright 2020 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/embed/embed.go and src/cmd/go/internal/load/pkg.go.
// See src/slices/LICENSE and PATENTS.

use super::{Parser, Result, Span};
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Text,
    Bytes,
    Files,
}

pub(crate) struct Binding {
    pub at: Span,
    pub name: String,
    pub kind: Kind,
    pub paths: Vec<String>,
    pub data: Option<Rc<Files>>,
}

pub(crate) struct Files(pub Vec<(String, Vec<u8>)>);

type Spec = (Span, Vec<String>);

fn names(mut s: &str, at: Span) -> Result<Vec<String>> {
    let mut result = Vec::new();
    while !s.trim_start().is_empty() {
        s = s.trim_start();
        let (path, rest) = if let Some(tail) = s.strip_prefix(['"', '`']) {
            let quote = s.as_bytes()[0] as char;
            let i = tail
                .find(quote)
                .ok_or_else(|| at.error("E002", "unclosed embedded file name"))?;
            (&tail[..i], &tail[i + 1..])
        } else {
            s.split_at(s.find(char::is_whitespace).unwrap_or(s.len()))
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return Err(at.error("E002", "separate embedded file names with whitespace"));
        }
        if path.contains(['\\', ':', '?', '*', '[', ']', '"', '`', '\0'])
            || path.split('/').any(|c| {
                matches!(c, "" | "." | "..")
                    || c.ends_with([' ', '.'])
                    || [".git", ".hg", ".svn", ".bzr", ".codex", ".agents"]
                        .iter()
                        .any(|dir| c.eq_ignore_ascii_case(dir))
            })
        {
            return Err(at
                .error("E101", format!("invalid embedded file name '{path}'"))
                .help("name a regular file inside the package using forward slashes"));
        }
        result.push(path.to_owned());
        s = rest;
    }
    if result.is_empty() {
        return Err(at.error("E002", "expected an embedded file name"));
    }
    Ok(result)
}

// Only a directive on its own line may annotate the next declaration.
pub(super) fn directives(s: &str, offset: usize, out: &mut BTreeMap<usize, Spec>) -> Result<()> {
    if !s.contains("//go:embed") {
        return Ok(());
    }
    let mut pending: Option<Spec> = None;
    for (i, line) in s.lines().enumerate() {
        let trimmed = line.trim_start();
        let number = offset + i + 1;
        if let Some(tail) = trimmed.strip_prefix("//go:embed") {
            if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
                continue;
            }
            let at = Span {
                line: number,
                column: line.len() - trimmed.len() + 1,
            };
            pending
                .get_or_insert_with(|| (at, Vec::new()))
                .1
                .extend(names(tail, at)?);
        } else if !trimmed.is_empty() && !trimmed.starts_with("//") {
            if let Some(spec) = pending.take() {
                out.insert(number, spec);
            }
        }
    }
    if let Some((at, _)) = pending {
        return Err(at.error("E002", "missing variable after //go:embed"));
    }
    Ok(())
}

pub(super) fn declaration(
    p: &mut Parser,
    alias: Option<&str>,
    (at, mut paths): Spec,
) -> Result<Binding> {
    let alias = alias.ok_or_else(|| {
        at.error(
            "E101",
            "//go:embed requires importing \"embed\" in this file",
        )
    })?;
    p.expect("var")?;
    let name = p.name()?;
    let kind = if p.eat("string") {
        Kind::Text
    } else if p.eat("[") {
        p.expect("]")?;
        p.expect("byte")?;
        Kind::Bytes
    } else if alias != "_" && p.eat(alias) {
        p.expect(".")?;
        p.expect("FS")?;
        Kind::Files
    } else {
        return Err(p
            .peek()
            .at
            .error("E102", "expected string, []byte or embed.FS"));
    };
    if kind != Kind::Files && paths.len() != 1 {
        return Err(at.error("E102", "embedded strings and byte slices require one file"));
    }
    paths.sort();
    paths.dedup();
    Ok(Binding {
        at,
        name,
        kind,
        paths,
        data: None,
    })
}
