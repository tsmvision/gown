use crate::frontend::{self, Expr, Statement, Value};
use crate::mir::*;
use crate::{Result, Span, Ty};
use std::collections::HashMap;

struct Signature {
    args: Vec<Ty>,
    ret: Ty,
}
type Table = HashMap<String, Signature>;
pub(crate) fn lower(fs: Vec<frontend::Function>) -> Result<Vec<Function>> {
    let mut table = Table::new();
    for f in &fs {
        if f.name == "println" || table.contains_key(&f.name) {
            return Err(f.at.error("E101", "duplicate or reserved function name"));
        }
        if f.name == "main" && (!f.args.is_empty() || f.ret != Ty::Unit) {
            return Err(f.at.error("E101", "expected func main() with no result"));
        }
        table.insert(
            f.name.clone(),
            Signature {
                args: f.args.iter().map(|a| a.2).collect(),
                ret: f.ret,
            },
        );
    }
    if !table.contains_key("main") {
        return Err(Span { line: 1, column: 1 }.error("E101", "missing func main()"));
    }
    fs.into_iter().map(|f| lower_body(f, &table)).collect()
}

struct Builder<'a> {
    table: &'a Table,
    vars: HashMap<String, Slot>,
    out: Function,
    next: Temp,
}
fn lower_body(f: frontend::Function, table: &Table) -> Result<Function> {
    let mut b = Builder {
        table,
        vars: HashMap::new(),
        next: 0,
        out: Function {
            name: f.name,
            ret: f.ret,
            params: f.args.len(),
            locals: vec![],
            code: vec![],
        },
    };
    for (name, at, ty) in f.args {
        b.declare(name, ty, at)?;
    }
    let mut ended = false;
    for s in f.body {
        let at = s.at;
        if ended {
            return Err(at.error("E103", "statement after return"));
        }
        match s.kind {
            Statement::Let(
                name,
                Expr {
                    kind: Value::Address(owner, unique),
                    ..
                },
            ) => {
                let src = b.slot(&owner, at)?;
                if b.ty(src) != Ty::Int {
                    return Err(at.error("E102", "only local integers can be borrowed directly"));
                }
                let dst = b.declare(name, if unique { Ty::Unique } else { Ty::Shared }, at)?;
                b.emit(at, Action::Bind(dst, src));
            }
            Statement::Let(name, e) => {
                let val = b.value(e)?;
                let dst = b.declare(name, Ty::Int, at)?;
                b.emit(at, Action::Store(dst, val));
            }
            Statement::Assign(name, via, e) => {
                let slot = b.place(&name, via, at)?;
                if b.ty(slot) == Ty::Shared {
                    return Err(at.error("E202", b.shared_write_message(slot)));
                }
                let val = b.value(e)?;
                b.emit(at, Action::Store(slot, val));
            }
            Statement::Return(opt) => {
                if opt.is_some() != (f.ret == Ty::Int) {
                    return Err(at.error("E103", "return type mismatch"));
                }
                let val = opt.map(|e| b.value(e)).transpose()?;
                b.emit(at, Action::Return(val));
                ended = true;
            }
            Statement::Eval(e) => {
                let Value::Call(name,mut args)=e.kind else{return Err(at.error("E102","expected a function call"))};
                if name == "println" {
                    if args.len() != 1 {
                        return Err(at.error("E102", "println takes one argument"));
                    }
                    let arg = args.pop().unwrap();
                    if let Value::Text(t) = arg.kind {
                        b.emit(at, Action::Text(t));
                    } else {
                        let x = b.value(arg)?;
                        b.emit(at, Action::Print(x));
                    }
                } else {
                    b.call(name, args, at)?;
                }
            }
        }
    }
    if !ended {
        if f.ret == Ty::Int {
            return Err(f.at.error("E103", "missing return"));
        }
        b.emit(f.at, Action::Return(None));
    }
    Ok(b.out)
}

impl Builder<'_> {
    fn emit(&mut self, at: Span, op: Action) {
        self.out.code.push(Instruction { at, op })
    }
    fn temp(&mut self) -> Temp {
        let n = self.next;
        self.next += 1;
        n
    }
    fn declare(&mut self, name: String, ty: Ty, at: Span) -> Result<Slot> {
        if self.vars.contains_key(&name) || self.table.contains_key(&name) || name == "println" {
            return Err(at.error("E101", format!("duplicate or reserved name '{name}'")));
        }
        let i = self.out.locals.len();
        self.vars.insert(name.clone(), i);
        self.out.locals.push(Local { name, ty });
        Ok(i)
    }
    fn slot(&self, name: &str, at: Span) -> Result<Slot> {
        self.vars
            .get(name)
            .copied()
            .ok_or_else(|| at.error("E101", format!("unknown variable '{name}'")))
    }
    fn ty(&self, s: Slot) -> Ty {
        self.out.locals[s].ty
    }
    fn shared_write_message(&self, slot: Slot) -> String {
        let name = &self.out.locals[slot].name;
        // Only look up the original binding on the error path. Borrowing
        // the reference itself would not grant write access to its owner.
        for inst in &self.out.code {
            if let Action::Bind(dst, src) = &inst.op {
                if *dst == slot {
                    let owner = &self.out.locals[*src].name;
                    return format!(
                        "'{name}' is read-only. For exclusive access, use '{name} := &mut {owner}' at line {}",
                        inst.at.line
                    );
                }
            }
        }
        format!("parameter '{name}' is read-only. For exclusive access, declare '{name} &mut int'")
    }
    fn place(&self, name: &str, indirect: bool, at: Span) -> Result<Slot> {
        let s = self.slot(name, at)?;
        if indirect == (self.ty(s) == Ty::Int) {
            return Err(at.error("E102", "expected an integer or a dereferenced reference"));
        }
        Ok(s)
    }
    fn value(&mut self, e: Expr) -> Result<Operand> {
        let at = e.at;
        match e.kind {
            Value::Int(v) => Ok(Operand::Literal(v)),
            Value::Read(name, via) => {
                let slot = self.place(&name, via, at)?;
                let t = self.temp();
                self.emit(at, Action::Load(t, slot));
                Ok(Operand::Temp(t))
            }
            Value::Binary(op, a, b) => {
                let x = self.value(*a)?;
                let y = self.value(*b)?;
                let t = self.temp();
                self.emit(at, Action::Compute(t, op, x, y));
                Ok(Operand::Temp(t))
            }
            Value::Call(name, args) => self
                .call(name, args, at)?
                .map(Operand::Temp)
                .ok_or_else(|| at.error("E102", "expected integer result")),
            _ => Err(at.error("E102", "expected integer expression")),
        }
    }
    fn call(&mut self, name: String, args: Vec<Expr>, at: Span) -> Result<Option<Temp>> {
        if name == "main" {
            return Err(at.error("E102", "main is the entry point"));
        }
        let sig = self
            .table
            .get(&name)
            .ok_or_else(|| at.error("E101", format!("unknown function '{name}'")))?;
        if args.len() != sig.args.len() {
            return Err(at.error(
                "E102",
                format!("'{name}' expects {} arguments", sig.args.len()),
            ));
        }
        let mut operands = vec![];
        // Value arguments are evaluated before the short, call-only loans begin.
        for (arg, expected) in args.into_iter().zip(&sig.args) {
            if *expected == Ty::Int {
                operands.push(Argument::Value(self.value(arg)?));
                continue;
            }
            let write = *expected == Ty::Unique;
            let s = match arg.kind {
                Value::Address(n, w) if write == w => self.place(&n, false, arg.at)?,
                Value::Address(n, false) if write => {
                    self.place(&n, false, arg.at)?;
                    return Err(arg.at.error(
                        "E102",
                        format!("'&{n}' is read-only. Pass '&mut {n}' for exclusive access"),
                    ));
                }
                Value::Read(n, false) => {
                    let s = self.slot(&n, arg.at)?;
                    if write && self.ty(s) == Ty::Shared {
                        return Err(arg.at.error("E203", self.shared_write_message(s)));
                    }
                    if write && self.ty(s) == Ty::Int {
                        return Err(arg
                            .at
                            .error("E203", format!("pass '&mut {n}' to allow mutation")));
                    }
                    s
                }
                _ => return Err(arg.at.error("E102", "borrow kind does not match parameter")),
            };
            operands.push(Argument::Borrow(s, write));
        }
        let dest = (sig.ret == Ty::Int).then(|| self.temp());
        self.emit(at, Action::Call(dest, name, operands));
        Ok(dest)
    }
}
