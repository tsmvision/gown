use super::*;

// Only loops have a continue target. A break bypasses the rest of the
// current body, but the enclosing header is still live at the join.
pub(super) struct Control {
    post: Option<Label>,
    end: Label,
    start: Slot,
    pub(super) has_break: bool,
}

impl Builder<'_> {
    pub(super) fn push_control(&mut self, post: Option<Label>, end: Label) {
        self.controls.push(Control {
            post,
            end,
            start: self.out.locals.len(),
            has_break: false,
        })
    }

    pub(super) fn transfer(&mut self, at: Span, is_break: bool) -> Result<()> {
        let control = self
            .controls
            .iter_mut()
            .rev()
            .find(|c| is_break || c.post.is_some())
            .ok_or_else(|| {
                at.error(
                    "E103",
                    if is_break {
                        "break requires an enclosing loop, switch or select"
                    } else {
                        "continue requires an enclosing loop"
                    },
                )
            })?;
        let dest = if is_break {
            control.has_break = true;
            control.end
        } else {
            control.post.unwrap()
        };
        let start = control.start;
        self.release_from(start, at);
        self.emit(at, Action::Jump(dest));
        Ok(())
    }

    pub(super) fn header_bindings(
        &mut self,
        init: Option<Box<Stmt>>,
        kind: &str,
    ) -> Result<Vec<(String, Slot)>> {
        let mut outer = Vec::new();
        if let Some(init) = init {
            match init.kind {
                Statement::Let(name, expr) => {
                    let (val, ty) = self.value(expr)?;
                    self.hide_for_header(&name, init.at, &mut outer)?;
                    let slot = self.declare(name, ty, Mode::Value, init.at)?;
                    self.emit(init.at, Action::Store(Place::local(slot), val));
                }
                Statement::Unpack(names, expr) => {
                    self.unpack(names, expr, init.at, Some(&mut outer))?
                }
                _ => {
                    return Err(init.at.error(
                        "E102",
                        format!("{kind} initializer requires a short declaration"),
                    ))
                }
            }
        }
        Ok(outer)
    }

    pub(super) fn switch(
        &mut self,
        at: Span,
        init: Option<Box<Stmt>>,
        tag: Option<Expr>,
        cases: Vec<frontend::Case>,
    ) -> Result<bool> {
        let start = self.out.locals.len();
        let outer = self.header_bindings(init, "a switch")?;
        let (value, ty) = if let Some(tag) = tag {
            let pos = tag.at;
            let (operand, ty) = self.value(tag)?;
            if !ty.is_integer() && ty != Ty::Bool {
                return Err(pos.error("E102", "switch tag must be int, uint32 or bool"));
            }
            (operand, ty)
        } else {
            (Operand::Literal(1), Ty::Bool)
        };

        // Dispatch first, so a default in the middle still runs only after
        // every test fails. Each success skips all remaining expressions.
        let join = self.label();
        let mut default = None;
        let mut bodies = Vec::new();
        let mut constants = HashMap::new();
        for case in cases {
            let target = self.label();
            if case.matches.is_empty() {
                default = Some(target);
            }
            for expr in case.matches {
                let pos = expr.at;
                let constant = self.table.case_constant(&expr);
                let candidate = self.expected(expr, ty)?;
                if let Some(c) = constant {
                    if let Some(first) = constants.insert(c, pos) {
                        return Err(pos
                            .error("E102", "duplicate constant in switch")
                            .note(first, "first case with this value")
                            .help("keep one case for each constant value"));
                    }
                }
                let equal = self.compute(pos, Op::Eq, value, candidate, ty);
                let next = self.label();
                self.emit(pos, Action::Branch(equal, target, next));
                self.emit(pos, Action::Label(next));
            }
            bodies.push((case.at, target, case.body));
        }
        self.emit(at, Action::Jump(default.unwrap_or(join)));

        self.push_control(None, join);
        let mut reaches_join = default.is_none();
        for (pos, target, body) in bodies {
            self.emit(pos, Action::Label(target));
            if !self.block(body)? {
                reaches_join = true;
                self.emit(pos, Action::Jump(join));
            }
        }
        reaches_join |= self.controls.pop().unwrap().has_break;
        if reaches_join {
            self.emit(at, Action::Label(join));
            self.release_from(start, at);
        }
        self.vars.retain(|_, s| *s < start);
        self.vars.extend(outer);
        Ok(!reaches_join)
    }
}
