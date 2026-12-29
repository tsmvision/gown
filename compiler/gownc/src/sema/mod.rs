mod packages;
use crate::frontend::{self, Expr, Part, Path, Statement, Stmt, Type, Value};
use crate::mir::*;
use crate::{Element, Linkage, Mode, Op, Options, Profile, Result, Span, Ty};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
struct Signature {
    args: Vec<(Mode, Ty)>,
    ret: Ty,
}
#[derive(Default)]
struct Table {
    options: Options,
    generics: HashSet<String>,
    packages: HashSet<String>,
    types: HashMap<String, Ty>,
    fields: Vec<HashMap<String, usize>>,
    functions: HashMap<String, Signature>,
}
impl Table {
    fn require_alloc(&self, at: Span) -> Result<()> {
        if self.options.profile == Profile::Core {
            return Err(at.error("E302", "owned buffers require the alloc or std profile"));
        }
        Ok(())
    }
    fn resolve(&self, spec: &Type, at: Span) -> Result<Ty> {
        match spec {
            Type::Named(n) if n == "int" => Ok(Ty::Int),
            Type::Named(n) if n == "bool" => Ok(Ty::Bool),
            Type::Named(n) => self
                .types
                .get(n)
                .copied()
                .ok_or_else(|| at.error("E101", format!("unknown type '{n}'"))),
            Type::Array(len) => Ok(Ty::Array(*len)),
            Type::Buffer(kind) => {
                self.require_alloc(at)?;
                Ok(Ty::Buffer(*kind))
            }
        }
    }
    fn field(&self, ty: Ty, name: &str, at: Span) -> Result<usize> {
        let Ty::Record(id,_)=ty else{return Err(at.error("E102","expected a struct"))};
        self.fields[id]
            .get(name)
            .copied()
            .ok_or_else(|| at.error("E101", format!("unknown field '{name}'")))
    }
    fn method(&self, ty: Ty, name: &str, at: Span) -> Result<String> {
        let Ty::Record(id,_)=ty else{return Err(at.error("E102","method receiver must be a struct"))};
        Ok(format!("method.{id}.{name}"))
    }
}
fn builtin(n: &str) -> bool {
    matches!(n, "println" | "len" | "cap" | "make" | "append")
}

pub(crate) fn lower(module: frontend::Module, options: Options) -> Result<Vec<Function>> {
    let mut table = Table {
        options,
        ..Table::default()
    };
    let mut result = table.import(module.imports)?;
    for r in module.records {
        let id = table.fields.len();
        if table.packages.contains(&r.name)
            || builtin(&r.name)
            || r.name == "main"
            || table
                .types
                .insert(r.name, Ty::Record(id, r.fields.len()))
                .is_some()
        {
            return Err(r.at.error("E101", "duplicate or reserved type name"));
        }
        let mut fields = HashMap::new();
        for (idx, (name, at)) in r.fields.into_iter().enumerate() {
            if fields.insert(name, idx).is_some() {
                return Err(at.error("E101", "duplicate field name"));
            }
        }
        table.fields.push(fields);
    }
    let mut functions = table.specialize(module.functions)?;
    for f in &mut functions {
        if f.linkage != Linkage::Internal {
            if f.receiver.is_some()
                || matches!(
                    f.name.as_str(),
                    "main"
                        | "printf"
                        | "puts"
                        | "calloc"
                        | "free"
                        | "realloc"
                        | "malloc"
                        | "gown_alloc_zeroed"
                        | "gown_resize"
                        | "gown_release"
                )
            {
                return Err(f.at.error(
                    "E301",
                    "C functions require a free function and a non-runtime symbol",
                ));
            }
            if f.linkage == Linkage::Import && options.profile != Profile::Std {
                return Err(f
                    .at
                    .error("E302", "importing arbitrary C functions requires std"));
            }
        }
        if let Some(recv) = f.receiver.take() {
            let ty = table.resolve(&recv.ty, recv.at)?;
            if table.field(ty, &f.name, f.at).is_ok() {
                return Err(f.at.error("E101", "method conflicts with a field"));
            }
            f.name = table.method(ty, &f.name, f.at)?;
            f.args.insert(0, recv);
        }
        if table.generics.contains(&f.name)
            || table.packages.contains(&f.name)
            || builtin(&f.name)
            || table.functions.contains_key(&f.name)
            || table.types.contains_key(&f.name)
        {
            return Err(f.at.error("E101", "duplicate or reserved function name"));
        }
        let ret = f
            .ret
            .as_ref()
            .map(|t| match t {
                // Let core diagnose the actual allocation expression in a
                // result-producing body before rejecting its return type.
                Type::Buffer(kind) => Ok(Ty::Buffer(*kind)),
                _ => table.resolve(t, f.at),
            })
            .transpose()?
            .unwrap_or(Ty::Unit);
        if f.name == "main" && (!f.args.is_empty() || ret != Ty::Unit) {
            return Err(f.at.error("E101", "expected func main() with no result"));
        }
        let args = f
            .args
            .iter()
            .map(|p| Ok((p.mode, table.resolve(&p.ty, p.at)?)))
            .collect::<Result<Vec<_>>>()?;
        if f.linkage != Linkage::Internal
            && (!matches!(ret, Ty::Unit | Ty::Int)
                || args.iter().any(|&arg| arg != (Mode::Value, Ty::Int)))
        {
            return Err(f.at.error(
                "E301",
                "C parameters must be int values and the result must be int or absent",
            ));
        }
        table
            .functions
            .insert(f.name.clone(), Signature { args, ret });
    }
    if options.library && table.functions.contains_key("main") {
        return Err(Span { line: 1, column: 1 }
            .error("E101", "a library cannot define the main entry point"));
    }
    if !options.library && !table.functions.contains_key("main") {
        return Err(Span { line: 1, column: 1 }.error("E101", "missing func main()"));
    }
    for f in functions {
        result.push(lower_body(f, &table)?);
    }
    Ok(result)
}

struct Builder<'a> {
    table: &'a Table,
    vars: HashMap<String, Slot>,
    out: Function,
    next: Temp,
    labels: usize,
    loops: Vec<(Label, Label, Slot)>,
}
fn lower_body(f: frontend::Function, table: &Table) -> Result<Function> {
    let sig = &table.functions[&f.name];
    let mut b = Builder {
        table,
        vars: HashMap::new(),
        next: 0,
        labels: 0,
        loops: vec![],
        out: Function {
            linkage: f.linkage,
            name: f.name,
            ret: sig.ret,
            params: f.args.len(),
            locals: vec![],
            code: vec![],
        },
    };
    for (p, &(mode, ty)) in f.args.into_iter().zip(&sig.args) {
        b.declare(p.name, ty, mode, p.at)?;
    }
    if f.linkage == Linkage::Import {
        return Ok(b.out);
    }
    if !b.block(f.body)? {
        if sig.ret != Ty::Unit {
            return Err(f.at.error("E103", "missing return"));
        }
        b.release_from(0, f.at);
        b.emit(f.at, Action::Return(None));
    }
    if matches!(sig.ret, Ty::Buffer(_)) {
        table.require_alloc(f.at)?;
    }
    Ok(b.out)
}

impl Builder<'_> {
    fn emit(&mut self, at: Span, op: Action) {
        self.out.code.push(Instruction { at, op })
    }
    fn temp(&mut self) -> Temp {
        let id = self.next;
        self.next += 1;
        id
    }
    fn label(&mut self) -> Label {
        let id = self.labels;
        self.labels += 1;
        id
    }
    fn declare(&mut self, name: String, ty: Ty, mode: Mode, at: Span) -> Result<Slot> {
        if self.table.packages.contains(&name)
            || self.table.generics.contains(&name)
            || self.vars.contains_key(&name)
            || self.table.functions.contains_key(&name)
            || self.table.types.contains_key(&name)
            || builtin(&name)
        {
            return Err(at.error("E101", format!("duplicate or reserved name '{name}'")));
        }
        let s = self.out.locals.len();
        self.vars.insert(name.clone(), s);
        self.out.locals.push(Local { name, ty, mode });
        Ok(s)
    }
    fn slot(&self, name: &str, at: Span) -> Result<Slot> {
        self.vars
            .get(name)
            .copied()
            .ok_or_else(|| at.error("E101", format!("unknown variable '{name}'")))
    }
    fn shared_write_message(&self, slot: Slot) -> String {
        let name = &self.out.locals[slot].name;
        for inst in &self.out.code {
            if let Action::Bind(dst, src) = inst.op {
                if dst == slot {
                    let owner = &self.out.locals[src.slot].name;
                    if src.index.is_none() {
                        return format!("'{name}' is read-only. For exclusive access, use '{name} := &mut {owner}' at line {}",inst.at.line);
                    }
                    return format!(
                        "'{name}' is read-only. Borrow the element with '&mut' at line {}",
                        inst.at.line
                    );
                }
            }
        }
        let ty = match self.out.locals[slot].ty {
            Ty::Int => "int".into(),
            Ty::Bool => "bool".into(),
            Ty::Array(n) => format!("[{n}]int"),
            Ty::Buffer(Element::Byte) => "[]byte".into(),
            Ty::Buffer(Element::Int) => "[]int".into(),
            ty => self
                .table
                .types
                .iter()
                .find(|(_, t)| **t == ty)
                .map(|(n, _)| n.clone())
                .unwrap_or_default(),
        };
        format!("parameter '{name}' is read-only. For exclusive access, declare '{name} &mut {ty}'")
    }
    // Active owners are released in reverse declaration order. A moved slot
    // is zeroed by Move, so cleanup of a conditional move can be shared.
    fn release_from(&mut self, start: Slot, at: Span) {
        for s in (start..self.out.locals.len()).rev() {
            let l = &self.out.locals[s];
            if matches!(l.ty, Ty::Buffer(_))
                && l.mode == Mode::Value
                && self.vars.get(&l.name) == Some(&s)
            {
                self.emit(at, Action::Release(s))
            }
        }
    }
    fn check_borrow(&self, p: Place, at: Span) -> Result<()> {
        if p.index.is_some() && self.out.locals[p.slot].ty == Ty::Buffer(Element::Byte) {
            return Err(at.error("E102", "a byte element cannot be borrowed as an int"));
        }
        Ok(())
    }
    // A block ends in a terminator iff all its reachable exits transfer control.
    fn block(&mut self, body: Vec<Stmt>) -> Result<bool> {
        let start = self.out.locals.len();
        let mut ended = false;
        for s in body {
            if ended {
                return Err(s.at.error("E103", "unreachable statement"));
            }
            ended = self.statement(s)?;
        }
        if !ended {
            let at = self.out.code.last().map(|i| i.at).unwrap_or_default();
            self.release_from(start, at);
        }
        self.vars.retain(|_, s| *s < start);
        Ok(ended)
    }
    fn statement(&mut self, s: Stmt) -> Result<bool> {
        let at = s.at;
        match s.kind {
            Statement::Let(
                name,
                Expr {
                    kind: Value::View(owner),
                    ..
                },
            ) => {
                let src = self.slot(&owner, at)?;
                let local = &self.out.locals[src];
                if !matches!(local.ty, Ty::Buffer(_)) || local.mode != Mode::Value {
                    return Err(at.error("E102", "a full view needs an owned buffer"));
                }
                let dst = self.declare(name, local.ty, Mode::Shared, at)?;
                self.emit(at, Action::Bind(dst, Place::local(src)));
            }
            Statement::Let(
                name,
                Expr {
                    kind: Value::Address(path, unique),
                    ..
                },
            ) => {
                let src = self.place(path, at, true)?;
                self.check_borrow(src, at)?;
                // Local references never outlive a parent reborrow. Until
                // nested loans are modeled, only bind directly to owned storage.
                if self.out.locals[src.slot].mode != Mode::Value {
                    return Err(at.error("E102", "borrow an owned location directly"));
                }
                let dst = self.declare(
                    name,
                    self.out.ty(src),
                    if unique { Mode::Unique } else { Mode::Shared },
                    at,
                )?;
                self.emit(at, Action::Bind(dst, src));
            }
            Statement::Let(name, e) => {
                let (val, ty) = self.value(e)?;
                let dst = self.declare(name, ty, Mode::Value, at)?;
                self.emit(at, Action::Store(Place::local(dst), val))
            }
            Statement::Var(name, t, e) => {
                let ty = self.table.resolve(&t, at)?;
                let val = e.map(|e| self.expected(e, ty)).transpose()?;
                let s = self.declare(name, ty, Mode::Value, at)?;
                self.emit(
                    at,
                    match val {
                        Some(x) => Action::Store(Place::local(s), x),
                        None => Action::Zero(s),
                    },
                )
            }
            Statement::Multi(paths, exprs) => {
                if paths.len() != exprs.len() {
                    return Err(at.error("E102", "assignment count mismatch"));
                }
                let mut destinations = vec![];
                for path in paths {
                    let p = self.writable(path, at)?;
                    if self.out.ty(p) != Ty::Int {
                        return Err(
                            at.error("E102", "multiple assignment requires int destinations")
                        );
                    }
                    destinations.push(p);
                }
                let values = exprs
                    .into_iter()
                    .map(|e| self.expected(e, Ty::Int))
                    .collect::<Result<Vec<_>>>()?;
                for (p, x) in destinations.into_iter().zip(values) {
                    self.emit(at, Action::Store(p, x))
                }
            }
            Statement::Assign(path, e) => {
                let dest = self.writable(path, at)?;
                let val = self.expected(e, self.out.ty(dest))?;
                if matches!(self.out.ty(dest), Ty::Buffer(_)) {
                    if self.out.locals[dest.slot].mode != Mode::Value {
                        return Err(at.error("E102", "only an owner can replace the buffer"));
                    }
                    self.emit(at, Action::Release(dest.slot));
                }
                self.emit(at, Action::Store(dest, val));
            }
            Statement::Step(path, op) => {
                let dest = self.writable(path, at)?;
                if self.out.ty(dest) != Ty::Int {
                    return Err(at.error("E102", "increment and decrement require int"));
                }
                let src = self.load(dest, at);
                let res = self.compute(at, op, src, Operand::Literal(1));
                self.emit(at, Action::Store(dest, res));
            }
            Statement::Return(expr) => {
                if expr.is_some() != (self.out.ret != Ty::Unit) {
                    return Err(at.error("E103", "return type mismatch"));
                }
                let value = if let Some(e) = expr {
                    let (val, ty) = self.value(e)?;
                    if ty != self.out.ret {
                        return Err(at.error("E103", "return type mismatch"));
                    }
                    Some(val)
                } else {
                    None
                };
                self.release_from(0, at);
                self.emit(at, Action::Return(value));
                return Ok(true);
            }
            Statement::Eval(e) => {
                let Value::Call(recv,name,mut args)=e.kind else{return Err(at.error("E102","expected a function call"))};
                if recv.is_none() && name == "println" {
                    if self.table.options.profile != Profile::Std {
                        return Err(at.error("E302", "println requires the std profile"));
                    }
                    if args.len() != 1 {
                        return Err(at.error("E102", "println takes one argument"));
                    }
                    let arg = args.pop().unwrap();
                    if let Value::Text(t) = arg.kind {
                        self.emit(at, Action::Text(t))
                    } else {
                        let x = self.expected(arg, Ty::Int)?;
                        self.emit(at, Action::Print(x))
                    }
                } else if let Some((Operand::Temp(t), Ty::Buffer(_))) =
                    self.call(recv, name, args, at)?
                {
                    self.emit(at, Action::Discard(t));
                }
            }
            Statement::If(cond, yes, no) => {
                let test = self.expected(cond, Ty::Bool)?;
                let (then_label, else_label, join) = (self.label(), self.label(), self.label());
                self.emit(at, Action::Branch(test, then_label, else_label));
                self.emit(at, Action::Label(then_label));
                let a = self.block(yes)?;
                if !a {
                    self.emit(at, Action::Jump(join))
                }
                self.emit(at, Action::Label(else_label));
                let b = self.block(no)?;
                if !b {
                    self.emit(at, Action::Jump(join))
                }
                if a && b {
                    return Ok(true);
                }
                self.emit(at, Action::Label(join));
            }
            Statement::For(init, cond, step, body) => {
                let start = self.out.locals.len();
                if let Some(s) = init {
                    self.statement(*s)?;
                }
                let (test, run, post, end) =
                    (self.label(), self.label(), self.label(), self.label());
                self.emit(at, Action::Jump(test));
                self.emit(at, Action::Label(test));
                if let Some(c) = cond {
                    let x = self.expected(c, Ty::Bool)?;
                    self.emit(at, Action::Branch(x, run, end));
                } else {
                    self.emit(at, Action::Jump(run))
                }
                self.emit(at, Action::Label(run));
                self.loops.push((post, end, self.out.locals.len()));
                if !self.block(body)? {
                    self.emit(at, Action::Jump(post))
                }
                self.loops.pop();
                self.emit(at, Action::Label(post));
                if let Some(s) = step {
                    if matches!(s.kind, Statement::Let(..)) {
                        return Err(s.at.error("E102", "loop update cannot declare a variable"));
                    }
                    self.statement(*s)?;
                }
                self.emit(at, Action::Jump(test));
                self.emit(at, Action::Label(end));
                self.release_from(start, at);
                self.vars.retain(|_, s| *s < start);
            }
            Statement::Break | Statement::Continue => {
                let &(step, end, start) = self
                    .loops
                    .last()
                    .ok_or_else(|| at.error("E103", "expected an enclosing loop"))?;
                self.release_from(start, at);
                self.emit(
                    at,
                    Action::Jump(if matches!(s.kind, Statement::Break) {
                        end
                    } else {
                        step
                    }),
                );
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn writable(&mut self, path: Path, at: Span) -> Result<Place> {
        let dest = self.place(path, at, false)?;
        if self.out.locals[dest.slot].mode == Mode::Shared {
            return Err(at.error("E202", self.shared_write_message(dest.slot)));
        }
        Ok(dest)
    }
    fn place(&mut self, path: Path, at: Span, borrow: bool) -> Result<Place> {
        let slot = self.slot(&path.name, at)?;
        let local = &self.out.locals[slot];
        let index = match path.part {
            Part::Whole if borrow || local.mode == Mode::Value => None,
            Part::Deref if !borrow && local.mode != Mode::Value => None,
            Part::Field(field) => Some(Operand::Literal(
                self.table.field(local.ty, &field, at)? as i64
            )),
            Part::Index(i) => {
                let ty = local.ty;
                if !matches!(ty, Ty::Array(_) | Ty::Buffer(_)) {
                    return Err(at.error("E102", "expected an array or buffer"));
                }
                let pos = i.at;
                let idx = self.expected(*i, Ty::Int)?;
                if let Ty::Array(n) = ty {
                    if let Operand::Literal(v) = idx {
                        if v < 0 || v as usize >= n {
                            return Err(pos.error("E104", "array index out of bounds"));
                        }
                    } else {
                        self.emit(pos, Action::Bounds(idx, n))
                    }
                }
                Some(idx)
            }
            _ => return Err(at.error("E102", "expected a value or dereferenced reference")),
        };
        Ok(Place { slot, index })
    }
    fn load(&mut self, src: Place, at: Span) -> Operand {
        let t = self.temp();
        self.emit(at, Action::Load(t, src));
        Operand::Temp(t)
    }
    fn compute(&mut self, at: Span, op: Op, a: Operand, b: Operand) -> Operand {
        let t = self.temp();
        self.emit(at, Action::Compute(t, op, a, b));
        Operand::Temp(t)
    }
    fn expected(&mut self, e: Expr, ty: Ty) -> Result<Operand> {
        let at = e.at;
        let (v, actual) = self.value(e)?;
        if actual != ty {
            return Err(at.error("E102", format!("expected {ty:?}, got {actual:?}")));
        }
        Ok(v)
    }
    fn value(&mut self, e: Expr) -> Result<(Operand, Ty)> {
        let at = e.at;
        Ok(match e.kind {
            Value::Int(v) => (Operand::Literal(v), Ty::Int),
            Value::Bool(v) => (Operand::Literal(i64::from(v)), Ty::Bool),
            Value::Not(e) => {
                let v = self.expected(*e, Ty::Bool)?;
                (self.compute(at, Op::Eq, v, Operand::Literal(0)), Ty::Bool)
            }
            Value::Read(path) => {
                let p = self.place(path, at, false)?;
                let ty = self.out.ty(p);
                if matches!(ty, Ty::Buffer(_)) {
                    if self.out.locals[p.slot].mode != Mode::Value {
                        return Err(at.error("E205", "cannot move a buffer out of a borrow"));
                    }
                    let t = self.temp();
                    self.emit(at, Action::Move(t, p.slot));
                    (Operand::Temp(t), ty)
                } else {
                    (self.load(p, at), ty)
                }
            }
            Value::Binary(op, a, b) => {
                let (x, ty) = self.value(*a)?;
                let y = self.expected(*b, ty)?;
                if !(ty == Ty::Int || ty == Ty::Bool && matches!(op, Op::Eq | Op::Ne)) {
                    return Err(at.error("E102", "unsupported operands for binary operator"));
                }
                let result = if matches!(op, Op::Add | Op::Sub | Op::Mul) {
                    Ty::Int
                } else {
                    Ty::Bool
                };
                (self.compute(at, op, x, y), result)
            }
            Value::Record(name, items) => {
                let ty = self.table.resolve(&Type::Named(name), at)?;
                let mut fields = vec![];
                let mut seen = HashSet::new();
                for (name, pos, item) in items {
                    let idx = self.table.field(ty, &name, pos)?;
                    if !seen.insert(idx) {
                        return Err(pos.error("E101", "duplicate initializer"));
                    }
                    fields.push((idx, item));
                }
                self.literal(ty, fields, at)?
            }
            Value::Array(n, items) => {
                if items.len() > n {
                    return Err(at.error("E104", "too many array elements"));
                }
                self.literal(Ty::Array(n), items.into_iter().enumerate().collect(), at)?
            }
            Value::Buffer(kind, items) => {
                self.table.require_alloc(at)?;
                let n = Operand::Literal(items.len() as i64);
                let t = self.temp();
                self.emit(at, Action::Make(t, kind, n, n));
                let s = self.out.locals.len();
                let ty = Ty::Buffer(kind);
                self.out.locals.push(Local {
                    name: String::new(),
                    ty,
                    mode: Mode::Value,
                });
                self.emit(at, Action::Store(Place::local(s), Operand::Temp(t)));
                for (i, item) in items.into_iter().enumerate() {
                    let v = self.expected(item, Ty::Int)?;
                    self.emit(
                        at,
                        Action::Store(Place::element(s, Operand::Literal(i as i64)), v),
                    );
                }
                let result = self.temp();
                self.emit(at, Action::Move(result, s));
                (Operand::Temp(result), ty)
            }
            Value::Make(kind, args) => {
                self.table.require_alloc(at)?;
                if !(1..=2).contains(&args.len()) {
                    return Err(at.error("E102", "make needs length and optional capacity"));
                }
                let mut args = args.into_iter();
                let len = self.expected(args.next().unwrap(), Ty::Int)?;
                let cap = if let Some(e) = args.next() {
                    self.expected(e, Ty::Int)?
                } else {
                    len
                };
                let t = self.temp();
                self.emit(at, Action::Make(t, kind, len, cap));
                (Operand::Temp(t), Ty::Buffer(kind))
            }
            Value::View(_) | Value::Address(..) => {
                return Err(at.error("E205", "a borrowed view cannot escape as an owned value"))
            }
            Value::Call(None, name, args) if name == "append" => {
                if args.len() < 2 {
                    return Err(at.error("E102", "append needs a buffer and at least one element"));
                }
                let mut args = args.into_iter();
                let owner = args.next().unwrap();
                // Delay consuming a named owner until its own elements have
                // been evaluated. Preserve evaluation order for computed owners.
                let mut items = vec![];
                let (mut buf, ty) = if matches!(
                    owner.kind,
                    Value::Read(Path {
                        part: Part::Whole,
                        ..
                    })
                ) {
                    for item in args {
                        items.push(self.expected(item, Ty::Int)?)
                    }
                    self.value(owner)?
                } else {
                    let value = self.value(owner)?;
                    for item in args {
                        items.push(self.expected(item, Ty::Int)?)
                    }
                    value
                };
                let Ty::Buffer(kind)=ty else{return Err(at.error("E102","append requires an owned buffer"))};
                for x in items {
                    let t = self.temp();
                    self.emit(at, Action::Append(t, kind, buf, x));
                    buf = Operand::Temp(t)
                }
                (buf, ty)
            }

            Value::Call(None, op, args) if op == "len" || op == "cap" => {
                let [expr]=args.as_slice() else{return Err(at.error("E102","expected one array or buffer name"))};
                let Value::Read(Path{name,part:Part::Whole})=&expr.kind else{return Err(at.error("E102","expected an array or buffer name"))};
                let s = self.slot(name, at)?;
                match self.out.locals[s].ty {
                    Ty::Array(n) => (Operand::Literal(n as i64), Ty::Int),
                    Ty::Buffer(_) => {
                        let t = self.temp();
                        self.emit(at, Action::Length(t, s, op == "cap"));
                        (Operand::Temp(t), Ty::Int)
                    }
                    _ => return Err(at.error("E102", "expected array or buffer")),
                }
            }

            Value::Call(recv, name, args) => self
                .call(recv, name, args, at)?
                .ok_or_else(|| at.error("E102", "expected function result"))?,
            _ => return Err(at.error("E102", "expected a value expression")),
        })
    }
    fn literal(&mut self, ty: Ty, fields: Vec<(usize, Expr)>, at: Span) -> Result<(Operand, Ty)> {
        // The temporary has no source name. Each execution initializes it afresh.
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            name: String::new(),
            ty,
            mode: Mode::Value,
        });
        self.emit(at, Action::Zero(s));
        for (index, e) in fields {
            let v = self.expected(e, Ty::Int)?;
            self.emit(
                at,
                Action::Store(Place::element(s, Operand::Literal(index as i64)), v),
            );
        }
        Ok((self.load(Place::local(s), at), ty))
    }
    fn call(
        &mut self,
        recv: Option<String>,
        mut name: String,
        mut args: Vec<Expr>,
        at: Span,
    ) -> Result<Option<(Operand, Ty)>> {
        let mut method = false;
        let mut operands = vec![];
        if let Some(n) = recv.as_ref().filter(|s| self.table.packages.contains(*s)) {
            name = format!("{n}.{name}");
        } else if let Some(n) = recv {
            method = true;
            let slot = self.slot(&n, at)?;
            name = self.table.method(self.out.locals[slot].ty, &name, at)?;
            args.insert(
                0,
                Expr {
                    at,
                    kind: Value::Read(Path {
                        name: n,
                        part: Part::Whole,
                    }),
                },
            )
        }
        if self.table.generics.contains(&name) {
            if args.is_empty() {
                return Err(at.error("E102", "type inference needs a first argument"));
            }
            let (v, ty) = self.value(args.remove(0))?;
            let kind = match ty {
                Ty::Int => "int",
                Ty::Bool => "bool",
                _ => return Err(at.error("E102", "generic instances require scalar arguments")),
            };
            name = format!("{name}.{kind}");
            if !self.table.functions.contains_key(&name) {
                return Err(at.error("E102", "argument violates the type constraint"));
            }
            operands.push(Argument::Value(v, ty));
        }
        if name == "main" {
            return Err(at.error("E102", "main is the entry point"));
        }
        let sig = self
            .table
            .functions
            .get(&name)
            .ok_or_else(|| at.error("E101", format!("unknown function '{name}'")))?
            .clone();
        if args.len() + operands.len() != sig.args.len() {
            return Err(at.error(
                "E102",
                format!(
                    "'{name}' expects {} arguments",
                    sig.args.len() - usize::from(method)
                ),
            ));
        }
        let rest = sig.args.into_iter().skip(operands.len());
        for (i, (arg, (mode, ty))) in args.into_iter().zip(rest).enumerate() {
            if mode == Mode::Value {
                operands.push(Argument::Value(self.expected(arg, ty)?, ty));
                continue;
            }
            let write = mode == Mode::Unique;
            let auto_receiver = method && i == 0;
            let (path, explicit) = match arg.kind {
                Value::Address(p, w) => (p, Some(w)),
                Value::Read(p) if !matches!(p.part, Part::Deref) => (p, None),
                _ => return Err(arg.at.error("E102", "expected an addressable argument")),
            };
            let p = self.place(path, arg.at, true)?;
            self.check_borrow(p, arg.at)?;
            let local = &self.out.locals[p.slot];
            if self.out.ty(p) != ty {
                return Err(arg
                    .at
                    .error("E102", "borrowed type does not match parameter"));
            }
            if explicit.is_some() && p.index.is_none() && local.mode != Mode::Value {
                return Err(arg.at.error("E102", "pass an existing reference directly"));
            }
            if explicit == Some(!write) {
                let msg = if write {
                    if p.index.is_none() {
                        format!(
                            "'&{}' is read-only. Pass '&mut {}' for exclusive access",
                            local.name, local.name
                        )
                    } else {
                        "use '&mut' to change this element".into()
                    }
                } else {
                    "expected a shared borrow".into()
                };
                return Err(arg.at.error("E102", msg));
            }
            if write {
                if local.mode == Mode::Shared {
                    return Err(arg.at.error("E203", self.shared_write_message(p.slot)));
                }
                let reborrow = local.mode == Mode::Unique && p.index.is_none();
                if !auto_receiver && explicit.is_none() && !reborrow {
                    let msg = if p.index.is_some() {
                        "pass the element with '&mut' to allow mutation".into()
                    } else {
                        format!("pass '&mut {}' to allow mutation", local.name)
                    };
                    return Err(arg.at.error("E203", msg));
                }
            }
            operands.push(Argument::Borrow(p, write))
        }
        let dest = (sig.ret != Ty::Unit).then(|| (self.temp(), sig.ret));
        self.emit(at, Action::Call(dest, name, operands));
        Ok(dest.map(|(t, ty)| (Operand::Temp(t), ty)))
    }
}
