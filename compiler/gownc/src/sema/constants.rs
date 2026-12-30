//! Evaluate file constants and array dimensions without generating MIR.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Constant {
    pub(super) value: i64,
    pub(super) ty: Ty,
    pub(super) at: Span,
}

pub(super) fn mask(ty: Ty, at: Span) -> Result<i64> {
    match ty {
        Ty::Int => Ok(-1),
        Ty::Uint32 => Ok(i64::from(u32::MAX)),
        _ => Err(at.error("E102", "bitwise complement requires an integer")),
    }
}

pub(super) fn shift(op: Op, x: i64, count: i64, ty: Ty, at: Span) -> Result<i64> {
    if count < 0 {
        return Err(Op::negative_shift(at));
    }
    let bits = if ty == Ty::Uint32 { 32 } else { 64 };
    let n = op.shifted(x, count, ty);
    if matches!(op, Op::Shl)
        && x != 0
        && (count >= bits || (n >> count) != x || (ty == Ty::Uint32 && u32::try_from(n).is_err()))
    {
        return Err(at.error("E106", "constant left shift exceeds the operand type"));
    }
    Ok(n)
}

pub(super) fn arithmetic(op: Op, l: i64, r: i64, at: Span) -> Result<i64> {
    let (value, symbol) = match op {
        Op::BitAnd => (Some(l & r), "&"),
        Op::BitOr => (Some(l | r), "|"),
        Op::BitXor => (Some(l ^ r), "^"),
        Op::BitClear => (Some(l & !r), "&^"),
        Op::Add => (l.checked_add(r), "+"),
        Op::Sub => (l.checked_sub(r), "-"),
        Op::Mul => (l.checked_mul(r), "*"),
        Op::Div | Op::Rem if r == 0 => return Err(op.zero_divisor(at)),
        Op::Div => (l.checked_div(r), "/"),
        // The remainder of MIN and -1 is representable even though the quotient is not.
        Op::Rem => (Some(l.wrapping_rem(r)), "%"),
        _ => unreachable!(),
    };
    value.ok_or_else(|| {
        at.error(
            "E106",
            format!("constant expression {l} {symbol} {r} overflows a signed 64-bit int"),
        )
    })
}

pub(super) fn check_word(n: i64, at: Span) -> Result<()> {
    if u32::try_from(n).is_err() {
        return Err(at
            .error("E102", format!("constant {n} does not fit uint32"))
            .help("use an integer between 0 and 4294967295"));
    }
    Ok(())
}

pub(super) fn word_arithmetic(op: Op, l: i64, r: i64, at: Span) -> Result<i64> {
    let value = match op {
        Op::BitAnd => Some((l & r) as u32),
        Op::BitOr => Some((l | r) as u32),
        Op::BitXor => Some((l ^ r) as u32),
        Op::BitClear => Some((l & !r) as u32),
        Op::Add => (l as u32).checked_add(r as u32),
        Op::Sub => (l as u32).checked_sub(r as u32),
        Op::Mul => (l as u32).checked_mul(r as u32),
        Op::Div | Op::Rem if r == 0 => return Err(op.zero_divisor(at)),
        Op::Div => (l as u32).checked_div(r as u32),
        Op::Rem => (l as u32).checked_rem(r as u32),
        _ => unreachable!(),
    };
    value
        .map(i64::from)
        .ok_or_else(|| at.error("E106", "constant expression overflows uint32"))
}

fn binary(op: Op, a: Constant, b: Constant, at: Span) -> Result<Constant> {
    if matches!(op, Op::Shl | Op::Shr) {
        if !a.ty.is_integer() || !b.ty.is_integer() {
            return Err(at.error("E102", "shift operands must be integers"));
        }
        return Ok(Constant {
            value: shift(op, a.value, b.value, a.ty, at)?,
            ty: a.ty,
            at,
        });
    }
    let word = a.ty == Ty::Uint32 || b.ty == Ty::Uint32;
    if word && a.ty.is_integer() && b.ty.is_integer() {
        check_word(a.value, at)?;
        check_word(b.value, at)?;
    } else if a.ty != b.ty || (a.ty == Ty::Bool && !matches!(op, Op::Eq | Op::Ne)) {
        if a.ty == Ty::Bool && b.ty == Ty::Bool {
            if let Some(d) = op.bool_bit_error(at) {
                return Err(d);
            }
        }
        return Err(at.error("E102", "incompatible operands in a constant expression"));
    }
    let (l, r) = (a.value, b.value);
    let value = match op {
        Op::Eq => l == r,
        Op::Ne => l != r,
        Op::Lt => l < r,
        Op::Le => l <= r,
        Op::Gt => l > r,
        Op::Ge => l >= r,
        _ => {
            return Ok(Constant {
                value: if word {
                    word_arithmetic(op, l, r, at)?
                } else {
                    arithmetic(op, l, r, at)?
                },
                ty: if word { Ty::Uint32 } else { Ty::Int },
                at,
            });
        }
    };
    Ok(Constant {
        value: i64::from(value),
        ty: Ty::Bool,
        at,
    })
}

enum Step<'a> {
    Visit(&'a Expr),
    Finish(&'a frontend::Const, Option<&'a frontend::Const>),
    Binary(Op, Span),
    Logical(Logic, usize, Span),
    Not(Span),
    Complement(Span),
    Convert(Integer, Span),
}

// A long chain of forward references uses heap storage. Each named value
// is computed once, even when both operands refer to the same declaration.
struct Evaluator<'a> {
    table: &'a Table,
    declarations: HashMap<&'a str, &'a frontend::Const>,
    done: HashMap<String, Constant>,
}

impl<'a> Evaluator<'a> {
    fn new(table: &'a Table) -> Self {
        Self {
            table,
            declarations: HashMap::new(),
            done: HashMap::new(),
        }
    }

    fn evaluate(&mut self, expr: &'a Expr, root: Option<&'a frontend::Const>) -> Result<Constant> {
        let mut current = root;
        let mut active: HashSet<_> = root.into_iter().map(|decl| decl.name.as_str()).collect();
        let mut work = vec![Step::Visit(expr)];
        let mut stack = Vec::new();
        while let Some(step) = work.pop() {
            match step {
                Step::Visit(e) => {
                    let at = current
                        .filter(|decl| decl.repeated)
                        .map_or(e.at, |decl| decl.at);
                    match &e.kind {
                        Value::Int(value) => stack.push(Constant {
                            value: *value,
                            ty: Ty::Int,
                            at,
                        }),
                        Value::Bool(v) => stack.push(Constant {
                            value: i64::from(*v),
                            ty: Ty::Bool,
                            at,
                        }),
                        Value::Read(path) => {
                            if path.name == "iota" && matches!(path.part, Part::Whole) {
                                let Some(decl) = current else {
                                    return Err(at.error("E101", "iota requires a constant initializer"));
                                };
                                stack.push(Constant {
                                    value: decl.index as i64,
                                    ty: Ty::Int,
                                    at,
                                });
                                continue;
                            }
                            if let Some(value) = self.table.constant(path) {
                                stack.push(value);
                                continue;
                            }
                            let name = path.name.as_str();
                            if !matches!(path.part, Part::Whole) {
                                return Err(at.error("E101", "expected a visible scalar constant"));
                            }
                            if let Some(value) = self.done.get(name) {
                                stack.push(*value);
                                continue;
                            }
                            let Some(&decl) = self.declarations.get(name) else {
                                return Err(at.error("E101", format!("unknown constant '{name}'"))
                                    .help("use a file constant or a scalar literal"));
                            };
                            if !active.insert(name) {
                                return Err(at
                                    .error("E101", format!("constant cycle through '{name}'"))
                                    .note(decl.at, "the referenced constant is declared here")
                                    .help("remove the circular dependency between initializers"));
                            }
                            work.push(Step::Finish(decl, current));
                            current = Some(decl);
                            work.push(Step::Visit(&decl.init));
                        }
                        Value::Logical(op, terms) => {
                            // Both sides must be valid constant expressions,
                            // including operands that runtime execution skips.
                            work.push(Step::Logical(*op, terms.len(), at));
                            work.extend(terms.iter().rev().map(Step::Visit));
                        }
                        Value::Binary(op, left, right) => {
                            let pos = if matches!(op, Op::Div | Op::Rem | Op::Shl | Op::Shr)
                                && !matches!(current, Some(decl) if decl.repeated)
                            {
                                right.at
                            } else {
                                at
                            };
                            work.push(Step::Binary(*op, pos));
                            work.push(Step::Visit(right));
                            work.push(Step::Visit(left));
                        }
                        Value::Convert(kind, inner) => {
                            work.push(Step::Convert(*kind, at));
                            work.push(Step::Visit(inner));
                        }
                        Value::Complement(inner) => {
                            work.push(Step::Complement(at));
                            work.push(Step::Visit(inner));
                        }
                        Value::Not(inner) => {
                            work.push(Step::Not(at));
                            work.push(Step::Visit(inner));
                        }
                        _ => return Err(at
                            .error("E102", "expected a constant integer or Boolean expression")
                            .help(
                                "use literals, scalar constants and pure arithmetic or comparisons",
                            )),
                    }
                }
                Step::Finish(decl, previous) => {
                    current = previous;
                    let mut result = *stack.last().unwrap();
                    result.at = decl.at;
                    self.done.insert(decl.name.clone(), result);
                    active.remove(decl.name.as_str());
                }
                Step::Logical(op, count, at) => {
                    let stop = matches!(op, Logic::Or);
                    let mut result = !stop;
                    for term in stack.drain(stack.len() - count..) {
                        if term.ty != Ty::Bool {
                            return Err(term.at.error("E102", "logical operands must be Boolean"));
                        }
                        if (term.value != 0) == stop {
                            result = stop;
                        }
                    }
                    stack.push(Constant {
                        value: i64::from(result),
                        ty: Ty::Bool,
                        at,
                    });
                }
                Step::Binary(op, at) => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    let value = binary(op, left, right, at).map_err(|error| {
                        if let Some(decl) = current.filter(|decl| decl.repeated) {
                            let error = error.note(
                                decl.init.at,
                                format!(
                                    "original initializer evaluated with iota = {}",
                                    decl.index
                                ),
                            );
                            if error.help.is_some() {
                                error
                            } else {
                                error.help(
                                    "supply a new initializer or keep the computed value in range",
                                )
                            }
                        } else {
                            error
                        }
                    })?;
                    stack.push(value);
                }
                Step::Convert(kind, at) => {
                    let mut value = stack.pop().unwrap();
                    if !value.ty.is_integer() {
                        return Err(
                            at.error("E102", "integer conversion requires an integer operand")
                        );
                    }
                    if kind == Integer::Uint32 {
                        check_word(value.value, at)?;
                    }
                    value.ty = kind.ty();
                    stack.push(value);
                }
                Step::Complement(at) => {
                    let mut v = stack.pop().unwrap();
                    v.value ^= mask(v.ty, at)?;
                    stack.push(v);
                }
                Step::Not(at) => {
                    let mut value = stack.pop().unwrap();
                    if value.ty != Ty::Bool {
                        return Err(at.error("E102", "constant negation requires a Boolean"));
                    }
                    value.value = 1 - value.value;
                    stack.push(value);
                }
            }
        }
        Ok(stack.pop().unwrap())
    }
}

impl Table {
    pub(super) fn constant(&self, path: &Path) -> Option<Constant> {
        match &path.part {
            Part::Whole => self.constants.get(&path.name).copied(),
            Part::Field(member) => {
                let prefix = self.package(&path.name)?;
                self.constants.get(&format!("{prefix}.{member}")).copied()
            }
            _ => None,
        }
    }

    pub(super) fn register_constants(&mut self, declarations: &[frontend::Const]) -> Result<()> {
        let mut evaluator = Evaluator::new(self);
        for decl in declarations {
            let name = decl.name.as_str();
            if name == "_" {
                continue;
            }
            if matches!(name, "main" | "iota")
                || builtin(name)
                || self.packages.contains_key(name)
                || self.types.contains_key(name)
            {
                return Err(decl
                    .at
                    .error("E101", format!("reserved or duplicate constant '{name}'")));
            }
            if let Some(first) = evaluator.declarations.insert(name, decl) {
                return Err(decl
                    .at
                    .error("E101", format!("duplicate constant '{name}'"))
                    .note(first.at, "first declared here"));
            }
        }
        for decl in declarations {
            if !evaluator.done.contains_key(&decl.name) {
                let mut value = evaluator.evaluate(&decl.init, Some(decl))?;
                if decl.name != "_" {
                    value.at = decl.at;
                    evaluator.done.insert(decl.name.clone(), value);
                }
            }
        }
        self.constants.extend(evaluator.done);
        Ok(())
    }

    pub(super) fn case_constant(&self, expr: &Expr) -> Option<i64> {
        Evaluator::new(self)
            .evaluate(expr, None)
            .ok()
            .map(|c| c.value)
    }

    pub(super) fn dimension(&self, expr: &Expr) -> Result<usize> {
        let n = Evaluator::new(self).evaluate(expr, None)?;
        if !n.ty.is_integer() || !(0..=65536).contains(&n.value) {
            return Err(expr.at.error(
                "E102",
                "array length must be an integer constant from 0 through 65536",
            ));
        }
        Ok(n.value as usize)
    }
}
