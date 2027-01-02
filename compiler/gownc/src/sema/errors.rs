// Copyright 2018 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license.
// Adapt go1.27.5 src/errors/wrap.go, AsType and asType, to the checked
// error representation. See src/slices/LICENSE and PATENTS.
use super::*;

impl Builder<'_> {
    pub(super) fn error_as_type(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "errors.AsType requires a synchronous call"));
        }
        let Some(target) = name.strip_prefix("AsType.") else {
            return Err(at.error("E102", "errors.AsType needs an explicit error type")
                .help("use errors.AsType[error](err) or a concrete decoder error type"));
        };
        let ty = if target == "error" {
            Ty::Error
        } else {
            let canonical = self.table.qualified(target, at)?;
            match self.table.types.get(canonical.as_ref()) {
                Some(ty @ (Ty::DecodeError | Ty::CorruptInput(_))) => *ty,
                _ => return Err(at.error("E102", format!("unsupported errors.AsType target '{target}'"))
                    .help("use error, json.DecodeError, hex.InvalidByteError bzip2.StructuralError or a codec's CorruptInputError")),
            }
        };
        if args.len() != 1 {
            return Err(at.error("E102", "errors.AsType expects one error"));
        }
        let input = self.expected(args.into_iter().next().unwrap(), Ty::Error)?;
        // Each call starts with a zero result, even on a loop back edge.
        // Reuse errors.As so that matching never depends on displayed text.
        let result = self.begin_literal(ty, at);
        let place = Place::local(result);
        let ok = self.temp();
        if ty == Ty::Error {
            self.emit(at, Action::Store(place, input));
            self.emit(
                at,
                Action::Compute(ok, Op::Ne, input, Operand::Nil, Ty::Error),
            );
        } else {
            let symbol = match ty {
                Ty::CorruptInput(codec) => format!("errors.As.{}", codec.package()),
                _ => "errors.As".into(),
            };
            self.emit(
                at,
                Action::Call(
                    vec![(ok, Ty::Bool)],
                    symbol,
                    vec![
                        Argument::Value(input, Ty::Error, at),
                        Argument::Borrow(place, true, at),
                    ],
                ),
            );
        }
        let Operand::Temp(value) = self.finish_literal(result, at) else { unreachable!() };
        Ok(CallResult::Many(vec![(value, ty), (ok, Ty::Bool)]))
    }
}
