// Copyright 2024 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/slices/iter.go. See src/slices/LICENSE and PATENTS.
//! Materialize a single-value sequence. Only the result owns elements.
//! The producer remains a normal range loan through the last iteration.
use super::*;
use crate::OwnedItem;

impl Builder<'_> {
    pub(in crate::sema) fn collect_sequence(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", format!("slices.{name} requires a synchronous call")));
        }
        let append = name == "AppendSeq";
        let custom = matches!(name, "SortedFunc" | "SortedStableFunc");
        let count = 1 + usize::from(append || custom);
        if args.len() != count {
            return Err(at.error("E102", format!("slices.{name} expects {count} arguments")));
        }
        let mut args = args.into_iter();
        // Evaluate a moved prefix before borrowing the sequence source.
        let prefix = if append {
            Some(self.value(args.next().unwrap())?)
        } else {
            None
        };
        let input = args.next().unwrap();
        if let Some(producer) = self.part_producer(&input) {
            return self.collect_parts(name, input, producer, prefix, at);
        }
        let pos = input.at;
        let (view, projection) = self.range_sequence(input, 1)?;
        let key = matches!(projection, Projection::Keys);
        if !matches!(projection, Projection::Values | Projection::Keys) {
            return Err(pos
                .error(
                    "E102",
                    format!("slices.{name} expects a single-value sequence"),
                )
                .help("use slices.Values(a), maps.Keys(m) or maps.Values(m)"));
        }
        let source = self.out.locals[view].ty;
        let ty = match source {
            Ty::Map(m) => {
                let item = if key { m.key.ty() } else { m.item.ty() };
                match item {
                    Ty::INT => Ty::Buffer(Element::Int),
                    Ty::String => Ty::Owners(OwnedItem::Text, None),
                    _ => return Err(pos.error("E102", "expected integer or string entries")),
                }
            }
            Ty::Buffer(_) | Ty::Owners(OwnedItem::Text, None) => source,
            _ => return Err(pos.error("E102", "expected a sequence of integers, bytes or strings")),
        };
        let out = self.begin_literal(ty, at);
        let dest = Place::local(out);
        let initial = if let Some((value, actual)) = prefix {
            if ty != actual {
                return Err(pos.error(
                    "E102",
                    "AppendSeq element type differs from the destination",
                ));
            }
            value
        } else {
            // These producers yield exactly one element per source position.
            let n = self.temp();
            self.emit(pos, Action::Length(n, view, false));
            let n = Operand::Temp(n);
            let result = self.temp();
            let make = match ty {
                Ty::Buffer(e) => Action::Make(result, e, n, n),
                Ty::Owners(item, _) => Action::NewOwners(result, item, n, n),
                _ => unreachable!(),
            };
            self.emit(at, make);
            Operand::Temp(result)
        };
        self.emit(at, Action::Store(dest, initial));
        let state = self.start_range(pos, view, projection);
        let index = state.index;
        let value = self.sequence_element(view, index, key, ty, pos);
        if append {
            let old = self.finish_literal(out, at);
            let next = self.temp();
            let push = match ty {
                Ty::Buffer(e) => Action::Append(next, e, old, value),
                Ty::Owners(item, _) => Action::PushOwner(next, item, old, value),
                _ => unreachable!(),
            };
            self.emit(at, push);
            self.emit(at, Action::Store(dest, Operand::Temp(next)));
        } else {
            self.emit(at, Action::Store(Place::element(out, index), value));
        }
        self.emit(pos, Action::Jump(state.post));
        self.end_range(pos, state);

        if name == "Sorted" || custom {
            let mut operands = vec![Argument::Borrow(dest, true, at)];
            let sort = if let Some(cmp) = args.next() {
                if ty != Ty::Buffer(Element::Int) {
                    return Err(cmp
                        .at
                        .error("E102", "a custom comparator requires integer elements"));
                }
                let signature = self.table.functions["slices.SortFunc"].args[1].1;
                operands.push(self.callback_argument(cmp, signature)?);
                if name == "SortedFunc" {
                    "slices.SortFunc"
                } else {
                    "slices.SortStableFunc"
                }
            } else {
                match ty {
                    Ty::Buffer(Element::Int) => "slices.Sort",
                    Ty::Buffer(Element::Byte) => "slices.sortBytes",
                    Ty::Owners(OwnedItem::Text, None) => "slices.sortText",
                    _ => unreachable!(),
                }
            };
            self.emit(at, Action::Call(vec![], sort.into(), operands));
        }
        Ok(CallResult::Value(self.finish_literal(out, at), ty))
    }

    pub(super) fn sequence_element(
        &mut self,
        view: Slot,
        index: Operand,
        key: bool,
        result: Ty,
        at: Span,
    ) -> Operand {
        let item = self.temp();
        let map = matches!(self.out.locals[view].ty, Ty::Map(_));
        if map {
            self.emit(at, Action::MapIter(item, view, index, key));
        }
        let element = Place::element(view, index);
        if matches!(result, Ty::Buffer(_) | Ty::INT) {
            if !map {
                self.emit(at, Action::RangeLoad(item, element));
            }
            return Operand::Temp(item);
        }
        // A text entry belongs to the source. Keep the result independent
        // of future replacement or deletion, including dynamic map keys.
        let borrowed = if map {
            let slot = self.out.locals.len();
            self.out.locals.push(Local {
                at,
                name: String::new(),
                ty: Ty::String,
                mode: Mode::Shared,
            });
            self.emit(at, Action::MapBind(slot, Place::local(view), item));
            slot
        } else {
            self.inline_view(element, Ty::String, None, Mode::Shared, at)
        };
        let copy = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(copy, Ty::String)],
                "internal.decodedText".into(),
                vec![Argument::Borrow(Place::local(borrowed), false, at)],
            ),
        );
        Operand::Temp(copy)
    }
}
