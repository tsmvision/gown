//! Range evaluates the source once, then lends it to the loop condition.
// Copyright 2024 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/maps/iter.go and src/slices/iter.go.
// See src/slices/LICENSE and PATENTS.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::sema) enum Projection {
    Pairs,
    Keys,
    Values,
    Backward,
    Chunks(Operand, Element),
}

struct RangeState {
    cursor: Place,
    test: Label,
    post: Label,
    end: Label,
    position: Operand,
    index: Operand,
    projection: Projection,
}

mod collect;
mod parts;
pub(super) mod pull;

impl Builder<'_> {
    // Fuse the iterator with its immediate consumer. The only loan is the
    // original range source. Break and continue use the ordinary loop edges.
    fn range_sequence(&mut self, source: Expr, arity: usize) -> Result<(Slot, Projection)> {
        let at = source.at;
        let Value::Call(Some(Receiver::Name(alias)), name, args) = &source.kind else {
            return Ok((self.range_source(source)?, Projection::Pairs));
        };
        let package = self.table.package(alias);
        let projection = match (package, name.as_str()) {
            (Some("maps" | "slices"), "All") => Projection::Pairs,
            (Some("maps" | "slices"), "Values") => Projection::Values,
            (Some("maps"), "Keys") => Projection::Keys,
            (Some("slices"), "Backward") => Projection::Backward,
            (Some("slices"), "Chunk") => {
                if arity > 1 {
                    return Err(at.error("E102", "slices.Chunk yields one borrowed slice"));
                }
                let [data, size] = args.as_slice() else {
                    return Err(at.error("E102", "slices.Chunk expects a slice and a positive size"));
                };
                let view = self.range_source(data.clone())?;
                let Ty::Buffer(element) = self.out.locals[view].ty else {
                    return Err(data.at.error("E102", "slices.Chunk expects an integer or byte slice"));
                };
                let step = self.expected(size.clone(), Ty::INT)?;
                // Check even if the range is empty or the body ignores its argument.
                self.emit(
                    size.at,
                    Action::Call(
                        vec![],
                        "internal.checkChunk".into(),
                        vec![Argument::Value(step, Ty::INT, size.at)],
                    ),
                );
                return Ok((view, Projection::Chunks(step, element)));
            }
            _ => return Ok((self.range_source(source)?, Projection::Pairs)),
        };
        if arity > 1 && matches!(projection, Projection::Keys | Projection::Values) {
            return Err(at
                .error(
                    "E102",
                    format!("{alias}.{name} yields only one value per iteration"),
                )
                .help("bind one variable or use All to iterate over pairs"));
        }
        let [arg] = args.as_slice() else {
            return Err(at.error("E102", format!("{alias}.{name} expects one argument")));
        };
        let map = package == Some("maps");
        let view = self.range_source(arg.clone())?;
        let ty = self.out.locals[view].ty;
        let valid = if map {
            matches!(ty, Ty::Map(_))
        } else {
            matches!(ty, Ty::Buffer(_) | Ty::Owners(_, None))
        };
        if !valid {
            let wanted = if map { "a map" } else { "a slice" };
            return Err(arg
                .at
                .error("E102", format!("{alias}.{name} expects {wanted}")));
        }
        Ok((view, projection))
    }

    fn range_source(&mut self, expr: Expr) -> Result<Slot> {
        let at = expr.at;
        match expr.kind {
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => {
                let slot = self.slot(&name, at)?;
                let ty = self.out.locals[slot].ty;
                if !matches!(
                    ty,
                    Ty::Buffer(_) | Ty::Array(..) | Ty::Owners(..) | Ty::Map(_)
                ) {
                    return Err(at.error("E102", "range expects a fixed integer array or a buffer"));
                }
                Ok(self.inline_view(Place::local(slot), ty, None, Mode::Shared, at))
            }
            Value::View(..) | Value::Call(..) => {
                let slot = self.view_slot(expr, at)?;
                if self.out.locals[slot].ty == Ty::String {
                    return Err(at.error("E102", "range expects a fixed integer array or a buffer"));
                }
                Ok(slot)
            }
            _ => Err(at
                .error(
                    "E102",
                    "range expects an array or buffer name or a shared view",
                )
                .help("bind an owned buffer to a local before iterating")),
        }
    }

    // Go permits Range callbacks to reenter the same Map. Walk a frozen
    // copy, and release the gate before borrowing any callback captures.
    pub(super) fn sync_map_range(
        &mut self,
        slot: Slot,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "sync.Map.Range requires a synchronous callback"));
        }
        let invalid =
            |pos: Span| pos.error("E102", "sync.Map.Range requires one func(int, int) bool");
        if args.len() != 1 {
            return Err(invalid(at));
        }
        let callback = args.pop().unwrap();
        let target = match callback.kind {
            Value::Function(n) => n,
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) if !self.vars.contains_key(&name) => name,
            _ => return Err(invalid(callback.at)),
        };
        let sig = self
            .table
            .functions
            .get(&target)
            .ok_or_else(|| callback.at.error("E101", "unknown Range function"))?;
        if sig.args != [(Mode::Value, Ty::INT); 2]
            || sig.ret != [Ty::Bool]
            || !self.table.workers.contains(&target)
        {
            return Err(invalid(callback.at));
        }
        let ty = Ty::Map(crate::maps::Map {
            key: crate::maps::Key::Word(crate::Scalar::Integer(crate::Integer::Int)),
            ..crate::maps::Map::COUNTS
        });
        let t = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(t, ty)],
                "sync.mapSnapshot".into(),
                vec![Argument::Borrow(Place::local(slot), false, at)],
            ),
        );
        let data = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty,
            mode: Mode::Value,
        });
        self.emit(at, Action::Store(Place::local(data), Operand::Temp(t)));
        let state = self.start_range(at, data, Projection::Pairs);
        let mut values = vec![];
        for key in [true, false] {
            let item = self.temp();
            self.emit(at, Action::MapIter(item, data, state.index, key));
            values.push(Argument::Value(Operand::Temp(item), Ty::INT, at));
        }
        let more = self.temp();
        let result = vec![(more, Ty::Bool)];
        if target.starts_with("literal.") {
            self.call_sync_literal(None, target, values, result, at)?;
        } else {
            self.emit(at, Action::Call(result, target, values));
        }
        self.emit(
            at,
            Action::Branch(Operand::Temp(more), state.post, state.end),
        );
        self.end_range(at, state);
        self.emit(at, Action::Release(Place::local(data)));
        Ok(CallResult::Void)
    }

    pub(super) fn range_loop(
        &mut self,
        at: Span,
        names: Vec<(Span, String)>,
        source: Expr,
        body: Vec<Stmt>,
    ) -> Result<()> {
        if !names.is_empty() && names.iter().all(|(_, name)| name == "_") {
            return Err(names[0]
                .0
                .error("E101", "range declaration needs a new name")
                .help("use 'for range' without a declaration to ignore both results"));
        }
        let start = self.out.locals.len();
        if let Some(producer) = self.part_producer(&source) {
            self.range_parts(at, names, source, producer, body)?;
            self.vars.retain(|_, s| *s < start);
            return Ok(());
        }
        if let Value::Read(Path {
            ref name,
            part: Part::Whole,
        }) = source.kind
        {
            let s = self.slot(name, source.at)?;
            if matches!(self.out.locals[s].ty, Ty::Channel(_)) {
                return self.channel_range(at, names, source, body);
            }
        }
        let (view, projection) = self.range_sequence(source, names.len())?;
        let loop_state = self.start_range(at, view, projection);
        let RangeState {
            index, post, end, ..
        } = loop_state;
        for (i, (pos, name)) in names.into_iter().enumerate() {
            if name == "_" {
                continue;
            }
            if let Projection::Chunks(step, element) = projection {
                let t = self.temp();
                let width = match element {
                    Element::Byte => 1,
                    Element::Int => 8,
                };
                let source = Place::local(view);
                self.emit(
                    pos,
                    Action::Call(
                        vec![(t, Ty::View(ViewKind::Buffer(element)))],
                        "internal.chunkView".into(),
                        vec![
                            Argument::Borrow(source, false, pos),
                            Argument::Value(index, Ty::INT, pos),
                            Argument::Value(step, Ty::INT, pos),
                            Argument::Value(Operand::Literal(width), Ty::INT, pos),
                        ],
                    ),
                );
                let dst = self.declare(name, Ty::Buffer(element), Mode::Shared, pos)?;
                self.emit(pos, Action::Bind(dst, source, Some(t)));
                continue;
            }
            let i = if matches!(projection, Projection::Values) {
                1
            } else {
                i
            };
            let (value, ty) = if let Ty::Map(m) = self.out.locals[view].ty {
                let ty = if i == 0 { m.key.ty() } else { m.item.ty() };
                let t = self.temp();
                self.emit(pos, Action::MapIter(t, view, index, i == 0));
                if ty.needs_release() {
                    self.bind_entry(name, view, t, ty, pos)?;
                    continue;
                }
                (Operand::Temp(t), ty)
            } else if i == 0 {
                (index, Ty::INT)
            } else {
                let element = Place::element(view, index);
                if let Ty::Owners(k, _) = self.out.locals[view].ty {
                    let dst = self.declare(name, k.ty(), Mode::Shared, pos)?;
                    self.emit(pos, Action::Bind(dst, element, None));
                    continue;
                }
                let tmp = self.temp();
                self.emit(at, Action::RangeLoad(tmp, element));
                (Operand::Temp(tmp), self.out.ty(element))
            };
            let dst = self.declare(name, ty, Mode::Value, pos)?;
            self.emit(pos, Action::Store(Place::local(dst), value));
        }
        self.push_control(Some(post), end);
        if !self.block(body)? {
            self.emit(at, Action::Jump(post))
        }
        self.controls.pop();
        self.end_range(at, loop_state);
        self.vars.retain(|_, s| *s < start);
        Ok(())
    }

    fn start_range(&mut self, at: Span, view: Slot, projection: Projection) -> RangeState {
        // The user's index is a copy. Reassigning it must not skip an element.
        let cursor = Place::local(self.out.locals.len());
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::INT,
            mode: Mode::Value,
        });
        self.emit(at, Action::Zero(cursor.slot));
        let (test, run, post, end) = (self.label(), self.label(), self.label(), self.label());
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(test));
        let position = self.load(cursor, at);
        let len = self.temp();
        // This use keeps the view live along every back edge, including
        // continue and loops which only request indices.
        self.emit(at, Action::Length(len, view, false));
        let more = self.compute(at, Op::Lt, position, Operand::Temp(len), Ty::INT);
        self.emit(at, Action::Branch(more, run, end));
        self.emit(at, Action::Label(run));
        let index = if matches!(projection, Projection::Backward) {
            let remaining = self.compute(at, Op::Sub, Operand::Temp(len), position, Ty::INT);
            self.compute(at, Op::Sub, remaining, Operand::Literal(1), Ty::INT)
        } else {
            position
        };
        RangeState {
            cursor,
            test,
            post,
            end,
            position,
            index,
            projection,
        }
    }

    fn end_range(&mut self, at: Span, state: RangeState) {
        let RangeState {
            cursor,
            test,
            post,
            end,
            position,
            projection,
            ..
        } = state;
        self.emit(at, Action::Label(post));
        // A step larger than the entire slice can run only at position zero.
        let step = match projection {
            Projection::Chunks(n, _) => n,
            _ => Operand::Literal(1),
        };
        let next = self.compute(at, Op::Add, position, step, Ty::INT);
        self.emit(at, Action::Store(cursor, next));
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(end));
    }
}
