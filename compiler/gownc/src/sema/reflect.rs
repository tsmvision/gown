// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted from go1.0.1 src/pkg/reflect/type.go and deepequal.go.
// See upstream/go1.0.1/LICENSE and PATENTS.
use super::*;

// For the supported predeclared types each Go 1 Kind names one Gown type.
// Keep these tokens private. Named types will need distinct identities.
enum Input {
    Nil,
    Scalar(Operand, Ty),
    Text(Argument),
}

impl Input {
    fn identity(&self) -> i64 {
        match self {
            Self::Nil => 0,
            Self::Scalar(_, Ty::Bool) => 1,
            Self::Scalar(_, Ty::Number(n)) => match n {
                Integer::Int => 2, // Gown int64 is an alias of int.
                Integer::Int8 => 3,
                Integer::Int16 => 4,
                Integer::Int32 => 5,
                Integer::Uint8 => 8,
                Integer::Uint16 => 9,
                Integer::Uint32 => 10,
                Integer::Uint64 => 11,
            },
            Self::Scalar(_, Ty::Float(Float::F32)) => 13,
            Self::Scalar(_, Ty::Float(Float::F64)) => 14,
            Self::Text(_) => 24,
            Self::Scalar(..) => unreachable!("checked scalar reflection"),
        }
    }
}

impl Builder<'_> {
    fn reflect_input(&mut self, arg: Expr, temps: &mut Vec<Place>) -> Result<Input> {
        let at = arg.at;
        if matches!(arg.kind, Value::Nil) {
            return Ok(Input::Nil);
        }
        let input = if self.table.text(&arg).is_some()
            || self.string_place(&arg).is_some()
            || matches!(&arg.kind, Value::Call(recv, name, _) if recv.is_some() || !builtin(name))
        {
            self.equality_arg(arg, temps)?
        } else {
            let (v, ty) = self.value(arg)?;
            Argument::Value(v, ty, at)
        };
        match input {
            Argument::Value(v, ty @ (Ty::Number(_) | Ty::Bool | Ty::Float(_)), _) => {
                Ok(Input::Scalar(v, ty))
            }
            Argument::StaticString(_) => Ok(Input::Text(input)),
            Argument::Borrow(p, false, _) => {
                // TypeOf and unequal types still read the original place.
                // This must reach move and loan checking even if LLVM later
                // removes the unused descriptor load.
                self.load(p, at);
                Ok(Input::Text(input))
            }
            _ => Err(at.error(
                "E102",
                "reflection expects nil, a number, a Boolean or a string",
            )),
        }
    }

    pub(super) fn reflect_call(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E102", "reflection requires a direct call"));
        }
        let arity = if name == "TypeOf" { 1 } else { 2 };
        if args.len() != arity {
            return Err(at.error(
                "E102",
                format!(
                    "reflect.{name} expects {arity} argument(s), got {}",
                    args.len()
                ),
            ));
        }
        let mut args = args.into_iter();
        let mut temps = Vec::new();
        let a = self.reflect_input(args.next().unwrap(), &mut temps)?;
        let result = if let Some(arg) = args.next() {
            // Evaluate both sides before testing for nil and type identity.
            let b = self.reflect_input(arg, &mut temps)?;
            let equal = match (a, b) {
                (Input::Nil, Input::Nil) => Operand::Literal(1),
                (Input::Scalar(x, tx), Input::Scalar(y, ty)) if tx == ty => {
                    self.compute(at, Op::Eq, x, y, tx)
                }
                (Input::Text(x), Input::Text(y)) => {
                    let t = self.temp();
                    self.emit(
                        at,
                        Action::Call(vec![(t, Ty::Bool)], "string.equal".into(), vec![x, y]),
                    );
                    Operand::Temp(t)
                }
                _ => Operand::Literal(0),
            };
            CallResult::Value(equal, Ty::Bool)
        } else {
            CallResult::Value(Operand::Literal(a.identity()), Ty::ReflectType)
        };
        for p in temps.into_iter().rev() {
            self.emit(at, Action::Release(p));
        }
        Ok(result)
    }
}
