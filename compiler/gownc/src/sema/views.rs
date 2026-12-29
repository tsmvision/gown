//! Shared buffer results retain both a runtime pointer and a statically checked origin.
use super::*;

pub(super) enum CallResult {
    Void,
    Scanner(Place, Temp),
    Header(Place, Temp),
    Value(Operand, Ty),
    Many(Vec<(Temp, Ty)>),
    View {
        source: Place,
        kind: Element,
        pointer: Temp,
    },
}

impl CallResult {
    pub(super) fn value(self, at: Span) -> Result<(Operand, Ty)> {
        match self {
            Self::Value(v, t) => Ok((v, t)),
            Self::View { .. } => {
                Err(at.error("E205", "a borrowed view cannot become an owned value"))
            }
            Self::Many(results) => Err(at
                .error(
                    "E102",
                    format!("expected one value, got {} results", results.len()),
                )
                .help("bind all results in a short declaration")),
            Self::Header(..) => {
                Err(at.error("E205", "a header borrow cannot become an owned value"))
            }
            Self::Scanner(..) => Err(at.error("E205", "bind a scanner to a local with :=")),
            Self::Void => Err(at
                .error("E102", "this call returns no value")
                .help("use the call as a statement or call a function that returns a value")),
        }
    }
}

impl Builder<'_> {
    // An inline view must participate in last-use analysis just like a named
    // reference. An anonymous local has no source-level name or cleanup duty.
    pub(super) fn view_slot(&mut self, expr: Expr, at: Span) -> Result<Slot> {
        let (source, kind, pointer) = match expr.kind {
            Value::Call(recv, name, args) => {
                let result = self.call(recv, name, args, expr.at)?;
                let CallResult::View{source,kind,pointer}=result else{
                    return Err(at.error("E102","expected a borrowed buffer result"))
                };
                (source, kind, Some(pointer))
            }
            Value::View(name) => {
                let s = self.slot(&name, at)?;
                let Ty::Buffer(kind)=self.out.locals[s].ty else{
                    return Err(at.error("E102","expected a buffer"))
                };
                (Place::local(s), kind, None)
            }
            _ => return Err(at.error("E205", "expected a shared buffer view")),
        };
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::Buffer(kind),
            mode: Mode::Shared,
        });
        self.emit(at, Action::Bind(s, source, pointer));
        Ok(s)
    }

    pub(super) fn return_view(
        &mut self,
        expr: Option<Expr>,
        kind: Element,
        at: Span,
    ) -> Result<()> {
        let expr = expr.ok_or_else(|| at.error("E103", "missing borrowed result"))?;
        let s = match expr.kind {
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => self.slot(&name, at)?,
            Value::View(_) | Value::Call(..) => self.view_slot(expr, at)?,
            _ => return Err(at.error("E205", "return a view of one borrowed input")),
        };
        if self.out.locals[s].ty != Ty::Buffer(kind) {
            return Err(at.error("E103", "borrowed result element type mismatch"));
        }
        // Walk backwards through dominating, single-assignment reference
        // bindings. The root must be the sole borrowed parameter.
        let mut root = s;
        for inst in self.out.code.iter().rev() {
            if let Action::Bind(dst, p, _) = inst.op {
                if dst == root {
                    root = p.slot
                }
            }
        }
        if root >= self.out.params || self.out.locals[root].mode == Mode::Value {
            return Err(at
                .error(
                    "E205",
                    format!(
                        "view of '{}' would outlive its owner",
                        self.out.locals[root].name
                    ),
                )
                .note(
                    self.out.locals[root].at,
                    "this owner is released when the function returns",
                )
                .help("return an owned buffer or borrow from one input that survives the call"));
        }
        if self.out.locals[..self.out.params]
            .iter()
            .filter(|p| p.mode != Mode::Value)
            .count()
            != 1
        {
            return Err(at.error("E205", "a returned view needs exactly one borrowed input"));
        }
        self.release_from(0, at);
        self.emit(at, Action::ReturnView(s));
        Ok(())
    }
}
