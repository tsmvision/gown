//! Keep floating values as raw bits in slots and internal calls. Arithmetic
//! operates on IEEE scalars at the declared precision, without fast-math flags.
use super::{value, Op, Operand, Temp, Ty};
use crate::Float;
use std::fmt::Write;

fn real(k: Float) -> &'static str {
    match k {
        Float::F32 => "float",
        Float::F64 => "double",
    }
}

pub(super) fn compute(t: Temp, op: Op, x: &Operand, y: &Operand, k: Float) -> String {
    let (bits, f) = (k.bits(), real(k));
    let mut s = format!(
        "%left.fp{t} = bitcast i{bits} {} to {f}\n  %right.fp{t} = bitcast i{bits} {} to {f}\n  ",
        value(x),
        value(y)
    );
    let code = match op {
        Op::Add => "fadd",
        Op::Sub => "fsub",
        Op::Mul => "fmul",
        Op::Div => "fdiv",
        Op::Eq => "fcmp oeq",
        Op::Ne => "fcmp une",
        Op::Lt => "fcmp olt",
        Op::Le => "fcmp ole",
        Op::Gt => "fcmp ogt",
        Op::Ge => "fcmp oge",
        _ => unreachable!(),
    };
    write!(
        s,
        "%result.fp{t} = {code} {f} %left.fp{t}, %right.fp{t}\n  "
    )
    .unwrap();
    if code.starts_with("fcmp") {
        write!(s, "%t{t} = zext i1 %result.fp{t} to i64").unwrap();
    } else {
        write!(s, "%t{t} = bitcast {f} %result.fp{t} to i{bits}").unwrap();
    }
    s
}

pub(super) fn cast(t: Temp, x: &Operand, from: Ty, to: Ty) -> String {
    let v = value(x);
    let mut s = String::new();
    match (from, to) {
        (Ty::Number(k), Ty::Float(dst)) => {
            let op = if k.signed() { "sitofp" } else { "uitofp" };
            write!(
                s,
                "%cast.fp{t} = {op} i{} {v} to {}\n  ",
                k.bits(),
                real(dst)
            )
            .unwrap();
        }
        (Ty::Float(src), Ty::Float(dst)) => {
            let op = if src == Float::F32 {
                "fpext"
            } else {
                "fptrunc"
            };
            let f = real(src);
            write!(s,"%from.fp{t} = bitcast i{} {v} to {f}\n  %cast.fp{t} = {op} {f} %from.fp{t} to {}\n  ",src.bits(),real(dst)).unwrap();
        }
        (Ty::Float(src), Ty::Number(dst)) => {
            let f = real(src);
            let op = if dst.signed() { "fptosi" } else { "fptoui" };
            // Values in (min - 1, min) truncate to min too. When min - 1
            // rounds to min at source precision, min itself is inclusive.
            let min = dst.min() as f64;
            let edge = min - 1.0;
            let floor = if src == Float::F32 {
                (edge as f32) as f64
            } else {
                edge
            };
            let lower = if floor == min { "oge" } else { "ogt" };
            let low = floor.to_bits();
            let high = ((dst.max() + 1) as f64).to_bits();
            return format!(
                "%from.fp{t} = bitcast i{} {v} to {f}
  %low.fp{t} = fcmp {lower} {f} %from.fp{t}, 0x{low:016X}
  %high.fp{t} = fcmp olt {f} %from.fp{t}, 0x{high:016X}
  %fits.fp{t} = and i1 %low.fp{t}, %high.fp{t}
  br i1 %fits.fp{t}, label %ok.fp{t}, label %bad.fp{t}
bad.fp{t}:
  call void @llvm.trap()
  unreachable
ok.fp{t}:
  %t{t} = {op} {f} %from.fp{t} to i{}",
                src.bits(),
                dst.bits()
            );
        }
        _ => unreachable!(),
    }
    let Ty::Float(k)=to else {unreachable!()};
    write!(
        s,
        "%t{t} = bitcast {} %cast.fp{t} to i{}",
        real(k),
        k.bits()
    )
    .unwrap();
    s
}

pub(super) const FORMATS: &str = r#"@.fp32 = private constant [6 x i8] c"%.9g\0A\00"
@.fp64 = private constant [7 x i8] c"%.17g\0A\00"
@.fpnan = private constant [4 x i8] c"NaN\00"
@.fpinf = private constant [5 x i8] c"+Inf\00"
@.fpminusinf = private constant [5 x i8] c"-Inf\00"
"#;

pub(super) fn print(id: usize, x: &Operand, k: Float) -> String {
    let v = value(x);
    let widen = if k == Float::F32 {
        format!("%narrow.print{id} = bitcast i32 {v} to float\n  %wide.print{id} = fpext float %narrow.print{id} to double")
    } else {
        format!("%wide.print{id} = bitcast i64 {v} to double")
    };
    format!(
        "{widen}
  %nan.print{id} = fcmp uno double %wide.print{id}, %wide.print{id}
  %pos.print{id} = fcmp oeq double %wide.print{id}, 0x7FF0000000000000
  %neg.print{id} = fcmp oeq double %wide.print{id}, 0xFFF0000000000000
  %inf.print{id} = or i1 %pos.print{id}, %neg.print{id}
  %special.print{id} = or i1 %inf.print{id}, %nan.print{id}
  br i1 %special.print{id}, label %special.out{id}, label %finite.out{id}
special.out{id}:
  %inf.str{id} = select i1 %neg.print{id}, ptr @.fpminusinf, ptr @.fpinf
  %str.print{id} = select i1 %nan.print{id}, ptr @.fpnan, ptr %inf.str{id}
  call i32 @puts(ptr %str.print{id})
  br label %done.print{id}
finite.out{id}:
  call i32 (ptr, ...) @printf(ptr @.fp{}, double %wide.print{id})
  br label %done.print{id}
done.print{id}:",
        k.bits()
    )
}

// Embed the upstream table unchanged in the compiler. Emit the pairs only
// in a module using the decimal library. No Go installation is required.
pub(super) fn powers(out: &mut String) {
    let source = include_str!("../../../../library/strconv/upstream/pow10tab.go");
    let mut count = 0;
    out.push_str("@.decimal.powers = private constant [696 x { i64, i64 }] [\n");
    for line in source.lines() {
        let Some(pair) = line.trim().strip_prefix("{0x") else {continue};
        let (high, rest) = pair.split_once(", 0x").unwrap();
        let (low, _) = rest.split_once('}').unwrap();
        let hi = u64::from_str_radix(high, 16).unwrap();
        let lo = u64::from_str_radix(low, 16).unwrap();
        if count != 0 {
            out.push_str(",\n");
        }
        write!(out, "  {{ i64, i64 }} {{ i64 {hi}, i64 {lo} }}").unwrap();
        count += 1;
    }
    assert_eq!(count, 696);
    out.push_str("\n], align 8\n");
}
