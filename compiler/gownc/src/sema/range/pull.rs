// Copyright 2023 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/iter/iter.go. See src/slices/LICENSE and PATENTS.
//! Bind a pair of local functions to one borrowed sequence and private cursor.
use super::*;

#[derive(Clone)]
pub(in crate::sema) enum Handle {
    Next {
        input: Slot,
        cursor: Slot,
        projection: Projection,
    },
    Part {
        scanner: parts::Scanner,
        cursor: Slot,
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
        self.pulls.get(slot).cloned()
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
        if let Some(producer) = self.part_producer(&source) {
            if pair {
                return Err(pos
                    .error("E102", "string and byte sequences yield one value")
                    .help("use iter.Pull"));
            }
            let (scanner, _) = self.prepare_scanner(source, producer)?;
            return self.bind_cursor(names, at, outer, |cursor| Handle::Part {
                scanner: scanner.clone(),
                cursor,
            });
        }
        let valid = matches!(&source.kind, Value::Call(Some(Receiver::Name(alias)), op, _)
            if matches!((self.table.package(alias), pair, op.as_str()),
                (Some("slices"), false, "Values" | "Chunk") | (Some("slices"), true, "All" | "Backward")
                | (Some("maps"), false, "Keys" | "Values") | (Some("maps"), true, "All")));
        if !valid {
            let help = if pair {
                "pass slices.All(s), slices.Backward(s) or maps.All(m)"
            } else {
                "use a single-value slice, map, string or byte sequence"
            };
            return Err(pos
                .error("E102", format!("unsupported sequence for {call}"))
                .help(help));
        }
        let (input, projection) = self.range_sequence(source, if pair { 2 } else { 1 })?;
        match self.out.locals[input].ty {
            Ty::Buffer(_) | Ty::Owners(crate::OwnedItem::Text, None) => {}
            Ty::Map(m)
                if (matches!(projection, Projection::Values)
                    || matches!(m.key.ty(), Ty::INT | Ty::String))
                    && (matches!(projection, Projection::Keys)
                        || matches!(m.item.ty(), Ty::INT | Ty::String)) => {}
            _ => {
                return Err(pos.error(
                    "E102",
                    format!("{call} requires integer, byte or string elements"),
                ))
            }
        }
        self.bind_cursor(names, at, outer, |cursor| Handle::Next {
            input,
            cursor,
            projection,
        })
    }

    fn bind_cursor(
        &mut self,
        names: Vec<String>,
        at: Span,
        outer: Option<&mut Vec<(String, Slot)>>,
        next: impl Fn(Slot) -> Handle,
    ) -> Result<()> {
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
                next(cursor)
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
            Some(Handle::Next { .. } | Handle::Part { .. }) => {
                Err(expr.at.error("E205", "call next synchronously"))
            }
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
        let (input, cursor, projection) = match handle {
            Handle::Part { scanner, cursor } => return self.pull_part(scanner, cursor, at),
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
                projection,
            } => (input, cursor, projection),
        };
        if let Projection::Chunks(step, element) = projection {
            let out = vec![(self.temp(), Ty::Buffer(element)), (self.temp(), Ty::Bool)];
            let symbol = if element == Element::Byte {
                "iter.chunkByte"
            } else {
                "iter.chunkInt"
            };
            self.emit(
                at,
                Action::Call(
                    out.clone(),
                    symbol.into(),
                    vec![
                        Argument::Borrow(Place::local(input), false, at),
                        write(cursor),
                        Argument::Value(step, Ty::INT, at),
                    ],
                ),
            );
            return Ok(CallResult::Many(out));
        }
        let pair = !matches!(projection, Projection::Values);
        let symbol = match (pair, self.out.locals[input].ty) {
            (false, Ty::Buffer(Element::Int)) => "iter.nextInt",
            (false, Ty::Buffer(Element::Byte)) => "iter.nextByte",
            (true, Ty::Buffer(Element::Int)) => "iter.pairInt",
            (true, Ty::Buffer(Element::Byte)) => "iter.pairByte",
            _ => return Ok(self.pull_entries(input, cursor, projection, at)),
        };
        let backwards = pair.then_some(matches!(projection, Projection::Backward));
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

    // Advance once before indexing a dense map or a text slice. Both
    // outputs start at zero so exhausted cursors never touch the source.
    fn pull_entries(
        &mut self,
        input: Slot,
        cursor: Slot,
        projection: Projection,
        at: Span,
    ) -> CallResult {
        let map = if let Ty::Map(m) = self.out.locals[input].ty {
            Some(m)
        } else {
            None
        };
        let mut slots = vec![];
        if !matches!(projection, Projection::Values) {
            let key = map.map_or(Ty::INT, |m| m.key.ty());
            slots.push((self.begin_literal(key, at), key, true));
        }
        if !matches!(projection, Projection::Keys) {
            let item = map.map_or(Ty::String, |m| m.item.ty());
            slots.push((self.begin_literal(item, at), item, false));
        }
        let (length, pos, ok) = (self.temp(), self.temp(), self.temp());
        self.emit(at, Action::Length(length, input, false));
        let reverse = i64::from(matches!(projection, Projection::Backward));
        self.emit(
            at,
            Action::Call(
                vec![(pos, Ty::INT), (ok, Ty::Bool)],
                "iter.advance".into(),
                vec![
                    Argument::Borrow(Place::local(cursor), true, at),
                    Argument::Value(Operand::Temp(length), Ty::INT, at),
                    Argument::Value(Operand::Literal(reverse), Ty::Bool, at),
                ],
            ),
        );
        let (read, done) = (self.label(), self.label());
        self.emit(at, Action::Branch(Operand::Temp(ok), read, done));
        self.emit(at, Action::Label(read));
        let index = Operand::Temp(pos);
        for &(slot, ty, key) in &slots {
            let value = if key && map.is_none() {
                index
            } else {
                self.sequence_element(input, index, key, ty, at)
            };
            self.emit(at, Action::Store(Place::local(slot), value));
        }
        self.emit(at, Action::Jump(done));
        self.emit(at, Action::Label(done));
        let mut out = Vec::new();
        for (slot, ty, _) in slots {
            let Operand::Temp(t) = self.finish_literal(slot, at) else {unreachable!()};
            out.push((t, ty));
        }
        out.push((ok, Ty::Bool));
        CallResult::Many(out)
    }
}
