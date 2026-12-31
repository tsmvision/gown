// Copyright 2023 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// The representability and rounding checks adapt Go 1.27.5
// src/cmd/compile/internal/types2/const.go. See llvm/scheduler/LICENSE
// and llvm/scheduler/PATENTS.
use crate::{Integer, Op, Result, Span, Ty};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Float {
    F32,
    F64,
}

impl Float {
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "float32" => Some(Self::F32),
            "float64" => Some(Self::F64),
            _ => None,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::F32 => "float32",
            Self::F64 => "float64",
        }
    }
    pub(crate) fn bits(self) -> u32 {
        if self == Self::F32 {
            32
        } else {
            64
        }
    }
    pub(crate) fn decode(self, x: i64) -> f64 {
        match self {
            Self::F32 => f32::from_bits(x as u32) as f64,
            Self::F64 => f64::from_bits(x as u64),
        }
    }
    fn encode(self, x: f64) -> i64 {
        match self {
            Self::F32 => (x as f32).to_bits() as i64,
            Self::F64 => x.to_bits() as i64,
        }
    }
    fn finite(self, bits: i64, at: Span) -> Result<i64> {
        if self.decode(bits).is_finite() {
            Ok(bits)
        } else {
            Err(at.error(
                "E106",
                format!("constant is outside the finite {} range", self.name()),
            ))
        }
    }
    pub(crate) fn literal(self, s: &str, at: Span) -> Result<i64> {
        let bits = match self {
            Self::F32 => s.parse::<f32>().map(|x| x.to_bits() as i64),
            Self::F64 => s.parse::<f64>().map(|x| x.to_bits() as i64),
        }
        .map_err(|_| at.error("E001", "invalid floating-point literal"))?;
        self.finite(bits, at)
    }
    pub(crate) fn integer(self, k: Integer, x: i64) -> i64 {
        // Round once at the target precision, including for uint64.
        let n = k.number(x);
        match self {
            Self::F32 => (n as f32).to_bits() as i64,
            Self::F64 => (n as f64).to_bits() as i64,
        }
    }
    pub(crate) fn negative(self, x: i64) -> i64 {
        x ^ (1i64 << (self.bits() - 1))
    }
    pub(crate) fn convert(from: Ty, to: Ty, x: i64, at: Span, constant: bool) -> Result<i64> {
        match (from, to) {
            (Ty::Number(k), Ty::Float(dst)) => Ok(dst.integer(k, x)),
            (Ty::Float(src), Ty::Float(dst)) => {
                let bits = dst.encode(src.decode(x));
                if constant {
                    dst.finite(bits, at)
                } else {
                    Ok(bits)
                }
            }
            (Ty::Float(src), Ty::Number(k)) => {
                let n = src.decode(x);
                if !n.is_finite() || !k.fits(n.trunc() as i128) || (constant && n.fract() != 0.0) {
                    let msg = format!("cannot convert {n} to {}", k.name());
                    return Err(at.error(if constant { "E102" } else { "E105" }, msg).help(
                        if constant {
                            "use an integral constant in range"
                        } else {
                            "check for a finite value in the destination range before conversion"
                        },
                    ));
                }
                Ok((n.trunc() as i128) as i64)
            }
            _ => Err(at.error(
                "E102",
                "numeric conversion requires an integer or floating-point value",
            )),
        }
    }
    pub(crate) fn eval(self, op: Op, x: i64, y: i64, at: Span, constant: bool) -> Result<i64> {
        let (a, b) = (self.decode(x), self.decode(y));
        let result = match op {
            Op::Eq => return Ok(i64::from(a == b)),
            Op::Ne => return Ok(i64::from(a != b)),
            Op::Lt => return Ok(i64::from(a < b)),
            Op::Le => return Ok(i64::from(a <= b)),
            Op::Gt => return Ok(i64::from(a > b)),
            Op::Ge => return Ok(i64::from(a >= b)),
            Op::Div if constant && b == 0.0 => {
                return Err(at.error("E107", "floating-point constant division by zero"))
            }
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                // Keep operations at their declared precision.
                macro_rules! calculate {
                    ($a:expr,$b:expr) => {
                        match op {
                            Op::Add => $a + $b,
                            Op::Sub => $a - $b,
                            Op::Mul => $a * $b,
                            _ => $a / $b,
                        }
                        .to_bits() as i64
                    };
                }
                match self {
                    Self::F32 => calculate!(a as f32, b as f32),
                    Self::F64 => calculate!(a, b),
                }
            }
            _ => return Err(at.error("E102", "this operator requires integer operands")),
        };
        if constant {
            self.finite(result, at)
        } else {
            Ok(result)
        }
    }
}
