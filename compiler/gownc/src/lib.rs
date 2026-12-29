//! Gown's single-file compiler. Every public code generation path checks loans first.
#![forbid(unsafe_code)]
mod borrowck;
mod frontend;
mod llvm;
mod mir;
mod sema;

use std::fmt;

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub span: Span,
    pub code: &'static str,
    pub message: String,
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.span.line, self.span.column, self.code, self.message
        )
    }
}
impl std::error::Error for Diagnostic {}
impl Span {
    fn error(self, code: &'static str, msg: impl Into<String>) -> Diagnostic {
        Diagnostic {
            span: self,
            code,
            message: msg.into(),
        }
    }
}
type Result<T> = std::result::Result<T, Diagnostic>;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    Int,
    Bool,
    Record(usize, usize), // nominal type ID and integer field count
    Array(usize),
    Buffer(Element),
    Unit,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    Int,
    Byte,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Value,
    Shared,
    Unique,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

fn checked(source: &str) -> Result<Vec<mir::Function>> {
    let functions = sema::lower(frontend::parse(source)?)?;
    for f in &functions {
        borrowck::check(f)?;
    }
    Ok(functions)
}
pub fn check(source: &str) -> Result<()> {
    checked(source).map(|_| ())
}
pub fn emit_llvm(source: &str) -> Result<String> {
    Ok(llvm::module(&checked(source)?))
}
