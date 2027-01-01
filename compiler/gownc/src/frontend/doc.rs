// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted from Go 1.27.5 src/go/doc/exports.go, filterDecl, filterFieldList
// and fileExports. See ../llvm/scheduler/LICENSE and PATENTS.
use super::*;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

// Preserve spelling and parameter grouping without printing a body, comment
// after a declaration, or unrelated private declaration on the same line.
struct Spelling<'a> {
    lines: Vec<&'a str>,
    tokens: Vec<Token>,
}
impl<'a> Spelling<'a> {
    fn new(sources: &[&'a str]) -> Result<Self> {
        let mut lines = vec![""];
        let mut tokens = vec![];
        for s in sources {
            let base = lines.len() - 1;
            for mut t in lexer::lex(s)? {
                t.at.line += base;
                tokens.push(t);
            }
            lines.extend(s.lines());
            lines.push("");
        }
        Ok(Self { lines, tokens })
    }
    fn index(&self, at: Span) -> usize {
        self.tokens
            .partition_point(|t| (t.at.line, t.at.column) < (at.line, at.column))
    }
    fn comments(&self, at: Span, out: &mut String) {
        let mut top = at.line;
        while top > 1 && self.lines[top - 1].trim_start().starts_with("//") {
            top -= 1;
        }
        for line in &self.lines[top..at.line] {
            writeln!(out, "{}", line.trim()).unwrap();
        }
    }
    fn signature(&self, first: usize) -> String {
        let mut out = String::new();
        let mut last = Span::default();
        let mut signal = false;
        let mut channel = false;
        for t in &self.tokens[first..] {
            if t.end == 0 || matches!(t.kind, Kind::Sym(";")) {
                break;
            }
            if matches!(t.kind, Kind::Sym("{" | "}")) {
                if !signal {
                    break;
                }
                signal = matches!(t.kind, Kind::Sym("{"));
            } else {
                signal = channel && matches!(&t.kind,Kind::Id(n) if n=="struct");
                if !matches!(t.kind, Kind::Sym("<-")) {
                    channel = matches!(&t.kind,Kind::Id(n) if n=="chan");
                }
            }
            if !out.is_empty() && (t.at.line != last.line || t.at.column != last.column + 1) {
                out.push(' ');
            }
            out.push_str(&self.lines[t.at.line][t.at.column - 1..t.end]);
            last = Span {
                line: t.at.line,
                column: t.end,
            };
        }
        out
    }
}
fn visible(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_uppercase())
}
fn permission(m: Mode) -> &'static str {
    match m {
        Mode::Shared => "shared borrow",
        Mode::Unique => "exclusive borrow",
        Mode::Value => "by value",
    }
}
fn contracts<'a>(
    out: &mut String,
    args: impl Iterator<Item = &'a Param>,
    borrowed: bool,
    visitor: Option<&str>,
) {
    for p in args {
        let mode = if p.variadic {
            "variadic, owns the argument slice"
        } else if matches!(p.ty, Type::Callback(_))
            || matches!(&p.ty, Type::Named(n) if Some(n.as_str()) == visitor)
        {
            "synchronous callback"
        } else {
            permission(p.mode)
        };
        writeln!(out, "    {}: {mode}", p.name).unwrap();
        if borrowed && p.mode != Mode::Value {
            writeln!(out, "    result borrows from {}", p.name).unwrap();
        }
    }
}

pub(crate) fn public_api(module: Module, sources: &[&str]) -> Result<String> {
    let spelling = Spelling::new(sources)?;
    let visitor = module
        .imports
        .iter()
        .find(|i| i.path == "io/fs")
        .map(|i| format!("{}.WalkDirFunc", i.alias.as_deref().unwrap_or("fs")));
    let mut declarations = BTreeMap::new();
    let mut visited = HashSet::new();
    for c in module.constants.iter().filter(|c| visible(&c.name)) {
        let mut s = String::new();
        spelling.comments(c.at, &mut s);
        writeln!(s, "const {}", c.name).unwrap();
        declarations.insert((c.at.line, c.at.column), s);
    }
    for r in module.records.iter().filter(|r| visible(&r.name)) {
        if !visited.insert((r.at.line, r.at.column)) {
            continue;
        }
        let mut s = String::new();
        spelling.comments(r.at, &mut s);
        if r.repr_c {
            s.push_str("@repr(C)\n");
        }
        let head = spelling.signature(spelling.index(r.at));
        writeln!(s, "type {head} {{").unwrap();
        for f in r.fields.iter().filter(|f| visible(&f.name)) {
            // A grouped field may contain private names. Find only its type.
            let mut i = spelling.index(f.at) + 1;
            while matches!(spelling.tokens[i].kind, Kind::Sym(",")) {
                i += 2;
            }
            writeln!(s, "    {} {}", f.name, spelling.signature(i)).unwrap();
        }
        s.push_str("}\n");
        declarations.insert((r.at.line, r.at.column), s);
    }
    for it in module.interfaces.iter().filter(|it| visible(&it.name)) {
        let mut s = String::new();
        spelling.comments(it.at, &mut s);
        writeln!(s, "type {} interface {{", it.name).unwrap();
        for m in it.methods.iter().filter(|m| visible(&m.name)) {
            let prefix = if m.mode == Mode::Unique { "mut " } else { "" };
            writeln!(
                s,
                "    {prefix}{}",
                spelling.signature(spelling.index(m.at))
            )
            .unwrap();
            writeln!(s, "    receiver: {}", permission(m.mode)).unwrap();
            if m.signature.borrowed {
                s.push_str("    result borrows from receiver\n");
            }
            contracts(&mut s, m.signature.args.iter(), false, visitor.as_deref());
        }
        s.push_str("}\n");
        declarations.insert((it.at.line, it.at.column), s);
    }
    for f in &module.functions {
        if f.linkage == Linkage::Import || (!visible(&f.name) && f.linkage != Linkage::Export) {
            continue;
        }
        if let Some(Param {
            ty: Type::Named(name),
            ..
        }) = &f.receiver
        {
            if !visible(name) {
                continue;
            }
        }
        if !visited.insert((f.at.line, f.at.column)) {
            continue;
        }
        let mut s = String::new();
        let index = spelling.index(f.at);
        let first = spelling.tokens[..index]
            .iter()
            .rposition(|t| matches!(&t.kind,Kind::Id(n) if n=="func"))
            .unwrap_or(index);
        spelling.comments(spelling.tokens[first].at, &mut s);
        if f.linkage == Linkage::Export {
            s.push_str("export \"C\" ");
        }
        writeln!(s, "{}", spelling.signature(first)).unwrap();
        contracts(
            &mut s,
            f.receiver.iter().chain(&f.args),
            f.borrowed,
            visitor.as_deref(),
        );
        declarations.insert((f.at.line, f.at.column), s);
    }
    let mut out = format!("package {}\n", module.package);
    for decl in declarations.into_values() {
        out.push('\n');
        out.push_str(&decl);
    }
    Ok(out)
}
