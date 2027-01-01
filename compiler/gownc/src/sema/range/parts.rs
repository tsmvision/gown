// Copyright 2024 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapted from go1.27.5 src/{strings,bytes}/iter.go. See src/slices/LICENSE and PATENTS.
//! Invoke one Gown scanner step for each loop test. The result lends a
//! subrange of the original input. Only explicit collection copies it.
use super::*;
use crate::OwnedItem;

#[derive(Clone, Copy)]
pub(super) struct Producer {
    package: &'static str,
    step: &'static str,
    ty: Ty,
}

struct Parts {
    item: Slot,
    test: Label,
    end: Label,
    temps: Vec<Place>,
}

#[derive(Clone)]
pub(in crate::sema) struct Scanner {
    producer: Producer,
    view: Slot,
    inputs: Vec<Argument>,
}

impl Builder<'_> {
    pub(super) fn part_producer(&self, source: &Expr) -> Option<Producer> {
        let Value::Call(Some(Receiver::Name(alias)), name, _) = &source.kind else { return None };
        let (package, ty) = match self.table.package(alias)? {
            "strings" => ("strings", Ty::String),
            "bytes" => ("bytes", Ty::Buffer(Element::Byte)),
            _ => return None,
        };
        let step = match name.as_str() {
            "Lines" => "nextLine",
            "FieldsSeq" => "nextSpaceField",
            "FieldsFuncSeq" => "nextField",
            "SplitSeq" | "SplitAfterSeq" => "nextSplit",
            _ => return None,
        };
        Some(Producer { package, ty, step })
    }

    fn part_input(&mut self, expr: Expr, ty: Ty, temps: &mut Vec<Place>) -> Result<Slot> {
        let at = expr.at;
        if ty != Ty::String && self.table.text(&expr).is_some() {
            return Err(at
                .error("E102", "a bytes sequence requires []byte, found string")
                .help("pass a byte slice or use the corresponding strings function"));
        }
        let arg = match ty {
            Ty::String => self.text_operand(expr, temps)?,
            _ => match expr.kind {
                Value::View(..) => {
                    let slot = self.view_slot(expr, at)?;
                    Argument::Borrow(Place::local(slot), false, at)
                }
                Value::Call(recv, name, args) => match self.call(recv, name, args, at)? {
                    CallResult::View {
                        source,
                        kind,
                        descriptor,
                    } => {
                        let slot =
                            self.inline_view(source, kind.ty(), Some(descriptor), Mode::Shared, at);
                        Argument::Borrow(Place::local(slot), false, at)
                    }
                    other => {
                        let (value, kind) = other.value(at)?;
                        Argument::Value(value, kind, at)
                    }
                },
                Value::Buffer(..) | Value::Make(..) => {
                    Argument::Value(self.expected(expr, ty)?, ty, at)
                }
                _ => self.borrow_argument(expr, Mode::Shared, Some(ty), false)?.0,
            },
        };
        let p = match arg {
            Argument::StaticString(text) if ty == Ty::String => self.static_text(text, at),
            Argument::Borrow(p, false, _) if self.out.ty(p) == ty => p,
            Argument::Value(value, kind, _) if kind == ty => {
                let p = self.temporary_owner(value, kind, at);
                temps.push(p);
                p
            }
            _ => return Err(at.error("E102", format!("expected a shared {}", self.type_name(ty)))),
        };
        Ok(self.inline_view(p, ty, None, Mode::Shared, at))
    }

    pub(super) fn prepare_scanner(
        &mut self,
        input: Expr,
        producer: Producer,
    ) -> Result<(Scanner, Vec<Place>)> {
        let at = input.at;
        let Producer { package, step, ty } = producer;
        let Value::Call(_, name, args) = input.kind else { unreachable!() };
        let count = if matches!(step, "nextSplit" | "nextField") {
            2
        } else {
            1
        };
        if args.len() != count {
            return Err(at.error(
                "E102",
                format!("{package}.{name} expects {count} argument(s)"),
            ));
        }
        let mut args = args.into_iter();
        let mut temps = vec![];
        let view = self.part_input(args.next().unwrap(), ty, &mut temps)?;
        let source = Place::local(view);
        let mut inputs = vec![Argument::Borrow(source, false, at)];
        if let Some(second) = args.next() {
            if step == "nextSplit" {
                let pos = second.at;
                let sep = self.part_input(second, ty, &mut temps)?;
                inputs.push(Argument::Borrow(Place::local(sep), false, pos));
                inputs.push(Argument::Value(
                    Operand::Literal(i64::from(name == "SplitAfterSeq")),
                    Ty::Bool,
                    at,
                ));
            } else {
                let pred = self.table.functions[&format!("{package}.FieldsFunc")].args[1].1;
                inputs.push(self.callback_argument(second, pred)?);
            }
        }
        // Make temporary inputs participate in normal return cleanup. The
        // synthetic names are outside the source identifier alphabet.
        for temp in &temps {
            let key = format!("@iteration.{}", temp.slot);
            self.out.locals[temp.slot].name.clone_from(&key);
            self.vars.insert(key, temp.slot);
        }
        Ok((
            Scanner {
                producer,
                view,
                inputs,
            },
            temps,
        ))
    }

    fn start_parts(
        &mut self,
        input: Expr,
        producer: Producer,
        binding: Option<(Span, String)>,
    ) -> Result<Parts> {
        let at = input.at;
        let (scanner, temps) = self.prepare_scanner(input, producer)?;
        let pos = Place::local(self.begin_literal(Ty::INT, at));
        let (test, end) = (self.label(), self.label());
        self.emit(at, Action::Jump(test));
        self.emit(at, Action::Label(test));
        let index = self.load(pos, at);
        let item = self.scan_part(scanner, pos, index, end, binding, at)?;
        Ok(Parts {
            item,
            test,
            end,
            temps,
        })
    }

    fn scan_part(
        &mut self,
        scanner: Scanner,
        pos: Place,
        index: Operand,
        end: Label,
        binding: Option<(Span, String)>,
        at: Span,
    ) -> Result<Slot> {
        let Scanner {
            producer: Producer { package, step, ty },
            view,
            mut inputs,
        } = scanner;
        let source = Place::local(view);
        let run = self.label();
        inputs.push(Argument::Value(index, Ty::INT, at));
        let (low, high, next) = (self.temp(), self.temp(), self.temp());
        self.emit(
            at,
            Action::Call(
                vec![(low, Ty::INT), (high, Ty::INT), (next, Ty::INT)],
                format!("{package}.{step}"),
                inputs,
            ),
        );
        let low = Operand::Temp(low);
        let high = Operand::Temp(high);
        let more = self.compute(at, Op::Ge, low, Operand::Literal(0), Ty::INT);
        self.emit(at, Action::Branch(more, run, end));
        self.emit(at, Action::Label(run));
        self.emit(at, Action::Store(pos, Operand::Temp(next)));
        let part = self.temp();
        if ty == Ty::String {
            self.emit(at, Action::Slice(part, view, (low, at), (high, at)));
        } else {
            let size = self.compute(at, Op::Sub, high, low, Ty::INT);
            self.emit(
                at,
                Action::Call(
                    vec![(part, Ty::View(ViewKind::Buffer(Element::Byte)))],
                    "internal.chunkView".into(),
                    vec![
                        Argument::Borrow(source, false, at),
                        Argument::Value(low, Ty::INT, at),
                        Argument::Value(size, Ty::INT, at),
                        Argument::Value(Operand::Literal(1), Ty::INT, at),
                    ],
                ),
            );
        }
        let item = if let Some((pos, name)) = binding {
            let slot = self.declare(name, ty, Mode::Shared, pos)?;
            self.emit(pos, Action::Bind(slot, source, Some(part)));
            slot
        } else {
            self.inline_view(source, ty, Some(part), Mode::Shared, at)
        };
        Ok(item)
    }

    pub(super) fn pull_part(
        &mut self,
        scanner: Scanner,
        cursor: Slot,
        at: Span,
    ) -> Result<CallResult> {
        let ty = scanner.producer.ty;
        let output = self.begin_literal(ty, at);
        let live = self.begin_literal(Ty::Bool, at);
        let pos = Place::local(cursor);
        let index = self.load(pos, at);
        let active = self.compute(at, Op::Ge, index, Operand::Literal(0), Ty::INT);
        let (read, done) = (self.label(), self.label());
        self.emit(at, Action::Branch(active, read, done));
        self.emit(at, Action::Label(read));
        // Leave an exhausted scanner stopped. A successful step replaces
        // this sentinel before returning the part, including empty pieces.
        self.emit(at, Action::Store(pos, Operand::Literal(-1)));
        let item = self.scan_part(scanner, pos, index, done, None, at)?;
        let copy = if ty == Ty::String {
            "strings.Clone"
        } else {
            "bytes.Clone"
        };
        let value = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(value, ty)],
                copy.into(),
                vec![Argument::Borrow(Place::local(item), false, at)],
            ),
        );
        self.emit(
            at,
            Action::Store(Place::local(output), Operand::Temp(value)),
        );
        self.emit(at, Action::Store(Place::local(live), Operand::Literal(1)));
        self.emit(at, Action::Jump(done));
        self.emit(at, Action::Label(done));
        let Operand::Temp(value) = self.finish_literal(output, at) else { unreachable!() };
        let Operand::Temp(ok) = self.finish_literal(live, at) else { unreachable!() };
        Ok(CallResult::Many(vec![(value, ty), (ok, Ty::Bool)]))
    }

    fn end_parts(&mut self, at: Span, parts: Parts) {
        self.emit(at, Action::Label(parts.end));
        for p in parts.temps.into_iter().rev() {
            self.vars.remove(&self.out.locals[p.slot].name);
            self.emit(at, Action::Release(p));
        }
    }

    pub(super) fn range_parts(
        &mut self,
        at: Span,
        mut names: Vec<(Span, String)>,
        source: Expr,
        producer: Producer,
        body: Vec<Stmt>,
    ) -> Result<()> {
        if names.len() > 1 {
            return Err(source
                .at
                .error("E102", "a text or byte sequence yields one shared view"));
        }
        let parts = self.start_parts(source, producer, names.pop())?;
        self.push_control(Some(parts.test), parts.end);
        if !self.block(body)? {
            self.emit(at, Action::Jump(parts.test));
        }
        self.controls.pop();
        self.end_parts(at, parts);
        Ok(())
    }

    pub(super) fn collect_parts(
        &mut self,
        name: &str,
        input: Expr,
        producer: Producer,
        prefix: Option<(Operand, Ty)>,
        at: Span,
    ) -> Result<CallResult> {
        let (item, copy) = if producer.ty == Ty::String {
            (OwnedItem::Text, "strings.Clone")
        } else {
            (OwnedItem::Buffer(Element::Byte), "bytes.Clone")
        };
        let ty = Ty::Owners(item, None);
        if !(matches!(name, "Collect" | "AppendSeq") || name == "Sorted" && item == OwnedItem::Text)
        {
            return Err(input
                .at
                .error("E102", format!("slices.{name} cannot order these elements")));
        }
        let out = self.begin_literal(ty, at);
        let dest = Place::local(out);
        if let Some((value, kind)) = prefix {
            if kind != ty {
                return Err(input.at.error(
                    "E102",
                    "AppendSeq element type differs from the destination",
                ));
            }
            self.emit(at, Action::Store(dest, value));
        }
        let parts = self.start_parts(input, producer, None)?;
        let owned = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(owned, item.ty())],
                copy.into(),
                vec![Argument::Borrow(Place::local(parts.item), false, at)],
            ),
        );
        let prev = self.finish_literal(out, at);
        let next = self.temp();
        self.emit(
            at,
            Action::PushOwner(next, item, prev, Operand::Temp(owned)),
        );
        self.emit(at, Action::Store(dest, Operand::Temp(next)));
        self.emit(at, Action::Jump(parts.test));
        self.end_parts(at, parts);
        if name == "Sorted" {
            self.emit(
                at,
                Action::Call(
                    vec![],
                    "slices.sortText".into(),
                    vec![Argument::Borrow(dest, true, at)],
                ),
            );
        }
        Ok(CallResult::Value(self.finish_literal(out, at), ty))
    }
}
