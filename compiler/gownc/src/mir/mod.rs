//! Straight-line typed MIR. A Slot is an addressable local, a Temp is an i64 result.
use crate::{Op, Span, Ty};

pub(crate) type Slot = usize;
pub(crate) type Temp = usize;
pub(crate) struct Local {
    pub(crate) name: String,
    pub(crate) ty: Ty,
}
pub(crate) struct Function {
    pub(crate) name: String,
    pub(crate) ret: Ty,
    pub(crate) params: usize,
    pub(crate) locals: Vec<Local>,
    pub(crate) code: Vec<Instruction>,
}
pub(crate) struct Instruction {
    pub(crate) at: Span,
    pub(crate) op: Action,
}
pub(crate) enum Action {
    Load(Temp, Slot),
    Store(Slot, Operand),
    Bind(Slot, Slot),
    Compute(Temp, Op, Operand, Operand),
    Call(Option<Temp>, String, Vec<Argument>),
    Print(Operand),
    Text(String),
    Return(Option<Operand>),
}
pub(crate) enum Argument {
    Value(Operand),
    Borrow(Slot, bool),
}
pub(crate) enum Operand {
    Literal(i64),
    Temp(Temp),
}
