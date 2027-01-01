// Copyright 2023 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/iter/iter.go. See src/slices/LICENSE and PATENTS.
//! Bind a pair of local functions to one borrowed sequence and private cursor.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::sema) enum Handle {
    Next {
        input: Slot,
        cursor: Slot,
        symbol: &'static str,
        backwards: Option<bool>,
    },
    Stop(Slot),
}

fn binding(name: &str) -> String {
    format!("@pull.{name}")
}

impl Builder<'_> {
    pub(in crate::sema) fn pull_handle(&self, name: &str) -> Option<Handle> {
        if self.pulls.is_empty() {
            return None;
        }
        let slot = self.vars.get(&binding(name))?;
        self.pulls.get(slot).copied()
    }

    pub(in crate::sema) fn bind_pull(
        &mut self,
        names: Vec<String>,
        pair: bool,
        mut args: Vec<Expr>,
        at: Span,
        outer: Option<&mut Vec<(String, Slot)>>,
    ) -> Result<()> {
        let call = if pair { "iter.Pull2" } else { "iter.Pull" };
        if names.len() != 2 || args.len() != 1 {
            return Err(at.error(
                "E102",
                format!("{call} needs one sequence and two result names"),
            ));
        }
        let source = args.pop().unwrap();
        let pos = source.at;
        let valid = matches!(&source.kind, Value::Call(Some(Receiver::Name(alias)), op, _)
            if self.table.package(alias) == Some("slices")
                && matches!((pair, op.as_str()), (false,"Values") | (true,"All" | "Backward")));
        if !valid {
            let help = if pair {
                "pass slices.All(s) or slices.Backward(s)"
            } else {
                "pass slices.Values(s)"
            };
            return Err(pos
                .error("E102", format!("unsupported sequence for {call}"))
                .help(help));
        }
        let (input, projection) = self.range_sequence(source, if pair { 2 } else { 1 })?;
        let symbol = match (pair, self.out.locals[input].ty) {
            (false, Ty::Buffer(Element::Int)) => "iter.nextInt",
            (false, Ty::Buffer(Element::Byte)) => "iter.nextByte",
            (true, Ty::Buffer(Element::Int)) => "iter.pairInt",
            (true, Ty::Buffer(Element::Byte)) => "iter.pairByte",
            _ => return Err(pos.error("E102", format!("{call} requires integer or byte elements"))),
        };
        if let Some(hidden) = outer {
            for name in &names {
                self.hide_for_header(name, at, hidden)?;
            }
        }
        let mut position = None;
        for (i, name) in names.into_iter().enumerate() {
            if name == "_" {
                continue;
            }
            // Keep the same declaration and scope checks as method values.
            // Only the compiler can name the cursor as an ordinary integer.
            let slot = self.declare(name.clone(), Ty::INT, Mode::Value, at)?;
            self.vars.remove(&name);
            self.vars.insert(binding(&name), slot);
            let cursor = *position.get_or_insert_with(|| {
                self.emit(at, Action::Zero(slot));
                slot
            });
            let handle = if i == 0 {
                Handle::Next {
                    input,
                    cursor,
                    symbol,
                    backwards: pair.then_some(matches!(projection, Projection::Backward)),
                }
            } else {
                Handle::Stop(cursor)
            };
            self.pulls.insert(slot, handle);
        }
        Ok(())
    }

    pub(in crate::sema) fn defer_pull(&self, expr: &Expr) -> Result<bool> {
        let Value::Call(None, name, args) = &expr.kind else { return Ok(false) };
        match self.pull_handle(name) {
            None => Ok(false),
            // Leaving the frame already destroys this nonescaping cursor.
            // No suspended worker or pending yield needs a separate release.
            Some(Handle::Stop(_)) if args.is_empty() => Ok(true),
            Some(Handle::Stop(_)) => Err(expr.at.error("E102", "iterator stop takes no arguments")),
            Some(Handle::Next { .. }) => Err(expr.at.error("E205", "call next synchronously")),
        }
    }

    pub(in crate::sema) fn invoke_pull(
        &mut self,
        handle: Handle,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "iterator functions cannot run in another task"));
        }
        if !args.is_empty() {
            return Err(at.error("E102", "iterator functions take no arguments"));
        }
        let write = |cursor| Argument::Borrow(Place::local(cursor), true, at);
        let (input, cursor, symbol, backwards) = match handle {
            Handle::Stop(cursor) => {
                self.emit(
                    at,
                    Action::Call(vec![], "iter.stop".into(), vec![write(cursor)]),
                );
                return Ok(CallResult::Void);
            }
            Handle::Next {
                input,
                cursor,
                symbol,
                backwards,
            } => (input, cursor, symbol, backwards),
        };
        let mut operands = vec![
            Argument::Borrow(Place::local(input), false, at),
            write(cursor),
        ];
        let mut out = vec![(self.temp(), Ty::INT)];
        if let Some(reverse) = backwards {
            operands.push(Argument::Value(
                Operand::Literal(i64::from(reverse)),
                Ty::Bool,
                at,
            ));
            out.push((self.temp(), Ty::INT));
        }
        out.push((self.temp(), Ty::Bool));
        self.emit(at, Action::Call(out.clone(), symbol.into(), operands));
        Ok(CallResult::Many(out))
    }
}
