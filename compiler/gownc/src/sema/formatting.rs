// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapt go1.27.5 src/fmt/print.go doPrint and doPrintln. See src/slices/LICENSE
// and PATENTS. Classify arguments statically and keep the result in one owner.
use super::*;

impl Builder<'_> {
    pub(super) fn logger_print(
        &mut self,
        receiver: Option<String>,
        name: &str,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "logging requires a synchronous writer"));
        }
        let mut params = Vec::new();
        let symbol = if let Some(name) = receiver {
            let recv = Expr {
                at,
                kind: Value::Read(Path {
                    name,
                    part: Part::Whole,
                }),
            };
            let (logger, _) = self.borrow_argument(recv, Mode::Unique, Some(Ty::Logger), true)?;
            params.push(logger);
            "log.Logger.Output"
        } else {
            "log.Output"
        };
        let render = if name == "Print" {
            "Sprint"
        } else {
            "Sprintln"
        };
        let value = if matches!(args.last().map(|arg| &arg.kind), Some(Value::Spread(_))) {
            if args.len() != 1 {
                return Err(at.error(
                    "E102",
                    "logging requires one expanded integer slice or individual arguments",
                ));
            }
            let Value::Spread(items) = args.pop().unwrap().kind else {unreachable!()};
            let ty = Ty::Buffer(Element::Int);
            let data = self.expected(*items, ty)?;
            let t = self.temp();
            self.emit(
                at,
                Action::Call(
                    vec![(t, Ty::String)],
                    format!("log.fmt.{render}"),
                    vec![Argument::Value(data, ty, at)],
                ),
            );
            Operand::Temp(t)
        } else {
            self.print_arguments("log.fmt", render, args, at, site)?
                .value(at)?
                .0
        };
        let message = self.temporary_string(value, at);
        let status = self.temp();
        params.push(Argument::Value(Operand::Literal(2), Ty::INT, at));
        params.push(Argument::Borrow(message, false, at));
        self.emit(
            at,
            Action::Call(vec![(status, Ty::Error)], symbol.into(), params),
        );
        self.emit(at, Action::Release(message));
        Ok(CallResult::Void)
    }

    pub(super) fn mixed_print(&self, package: &str, name: &str, args: &[Expr]) -> bool {
        let fixed = match name {
            "Append" | "Appendln" | "Fprint" | "Fprintln" => 1,
            "Sprint" | "Sprintln" | "Print" | "Println" => 0,
            _ => return false,
        };
        // Leave expanded integer slices on the normal variadic path.
        self.table
            .functions
            .contains_key(&format!("{package}.{name}"))
            && !matches!(args.last().map(|e| &e.kind), Some(Value::Spread(_)))
            && args.iter().skip(fixed).any(|e| {
                self.text_candidate(e)
                    || matches!(
                        e.kind,
                        Value::Bool(_)
                            | Value::Not(_)
                            | Value::Logical(..)
                            | Value::Binary(
                                Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge,
                                ..
                            )
                    )
                    || self.argument_type(e) == Some(Ty::Bool)
            })
    }

    pub(super) fn print_arguments(
        &mut self,
        scope: &str,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "mixed fmt arguments require a synchronous call"));
        }
        let mut args = args.into_iter();
        let line = name.ends_with("ln");
        let buf = Ty::Buffer(Element::Byte);
        let mut dest = Vec::new();
        if name.starts_with('F') {
            let ty = self.table.functions[&format!("fmt.{name}")].args[0].1;
            let (w, _) =
                self.borrow_argument(args.next().unwrap(), Mode::Unique, Some(ty), false)?;
            dest.push(w);
        }
        let mut out = if name.starts_with("Append") {
            self.expected(args.next().unwrap(), buf)?
        } else {
            let slot = self.begin_literal(buf, at);
            self.finish_literal(slot, at)
        };
        let mut previous_text = false;
        for (i, arg) in args.enumerate() {
            let pos = arg.at;
            let mut temps = vec![];
            let item = if self.text_candidate(&arg) {
                self.text_operand(arg, &mut temps)?
            } else {
                let (v, ty) = self.value(arg)?;
                Argument::Value(v, ty, pos)
            };
            let helper = match &item {
                Argument::Value(_, Ty::INT, _) => "putInt",
                Argument::Value(_, Ty::Bool, _) => "putBool",
                Argument::Borrow(_, false, _) | Argument::StaticString(_) => "putText",
                _ => return Err(pos.error("E102", "fmt expects an int, bool or string")),
            };
            let text = helper == "putText";
            let space = i > 0 && (line || !previous_text && !text);
            previous_text = text;
            let t = self.temp();
            self.emit(
                pos,
                Action::Call(
                    vec![(t, buf)],
                    format!("{scope}.{helper}"),
                    vec![
                        Argument::Value(out, buf, pos),
                        item,
                        Argument::Value(Operand::Literal(i64::from(space)), Ty::Bool, pos),
                    ],
                ),
            );
            for p in temps {
                self.emit(pos, Action::Release(p));
            }
            out = Operand::Temp(t);
        }
        if line {
            let t = self.temp();
            self.emit(
                at,
                Action::Call(
                    vec![(t, buf)],
                    format!("{scope}.endLine"),
                    vec![Argument::Value(out, buf, at)],
                ),
            );
            out = Operand::Temp(t);
        }
        if name.starts_with("Append") {
            return Ok(CallResult::Value(out, buf));
        }
        dest.push(Argument::Value(out, buf, at));
        let t = self.temp();
        if name.starts_with('S') {
            self.emit(
                at,
                Action::Call(vec![(t, Ty::String)], format!("{scope}.endText"), dest),
            );
            return Ok(CallResult::Value(Operand::Temp(t), Ty::String));
        }
        let returns = vec![(t, Ty::INT), (self.temp(), Ty::Error)];
        let helper = if name.starts_with('F') {
            "endWrite"
        } else {
            "endConsole"
        };
        self.emit(
            at,
            Action::Call(returns.clone(), format!("{scope}.{helper}"), dest),
        );
        Ok(CallResult::Many(returns))
    }
}
