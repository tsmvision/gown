//! Shared buffer and string results retain both a runtime descriptor and a statically checked origin.
use super::*;

pub(super) enum CallResult {
    Void,
    StreamBorrow(Ty, Vec<Place>, Temp),
    Header(Place, Temp),
    Value(Operand, Ty),
    Many(Vec<(Temp, Ty)>),
    // A borrowed reader window or stream can travel with status results.
    // Keep its origin until the caller binds or discards each result.
    BorrowedMany {
        source: Place,
        values: Vec<(Temp, Ty)>,
    },
    View {
        source: Place,
        kind: ViewKind,
        descriptor: Temp,
    },
}

impl CallResult {
    pub(super) fn value(self, at: Span) -> Result<(Operand, Ty)> {
        match self {
            Self::Value(v, t) => Ok((v, t)),
            Self::View { .. } => {
                Err(at.error("E205", "a borrowed view cannot become an owned value"))
            }
            Self::Many(results)
            | Self::BorrowedMany {
                values: results, ..
            } => Err(at
                .error(
                    "E102",
                    format!("expected one value, got {} results", results.len()),
                )
                .help("bind all results in a short declaration")),
            Self::Header(..) => {
                Err(at.error("E205", "a header borrow cannot become an owned value"))
            }
            Self::StreamBorrow(
                Ty::BytesReader
                | Ty::StringReader
                | Ty::StreamReader
                | Ty::NopReader(_)
                | Ty::CodecReader(_)
                | Ty::BufferedReader
                | Ty::Bzip2Reader
                | Ty::FlateReader(_)
                | Ty::CsvReader
                | Ty::SectionReader
                | Ty::MultiReader,
                ..,
            ) => Err(at.error("E205", "bind a reader to a local with :=")),
            Self::StreamBorrow(Ty::BufferedWriter | Ty::CsvWriter | Ty::TabWriter, ..) => {
                Err(at.error("E205", "bind a buffered writer to a local with :="))
            }
            Self::StreamBorrow(Ty::ZipWriter, ..) => {
                Err(at.error("E205", "bind a ZIP writer to a local with :="))
            }
            Self::StreamBorrow(Ty::TarReader | Ty::TarWriter, ..) => {
                Err(at.error("E205", "bind a tar stream to a local with :="))
            }
            Self::StreamBorrow(Ty::LzwReader | Ty::LzwWriter, ..) => {
                Err(at.error("E205", "bind an LZW stream to a local with :="))
            }
            Self::StreamBorrow(Ty::GobEncoder | Ty::GobDecoder, ..) => {
                Err(at.error("E205", "bind a gob handle to a local with :="))
            }
            Self::StreamBorrow(Ty::OffsetWriter, ..) => {
                Err(at.error("E205", "bind an offset writer to a local with :="))
            }
            Self::StreamBorrow(Ty::CodecWriter(_), ..) => {
                Err(at.error("E205", "bind an encoder to a local with :="))
            }
            Self::StreamBorrow(Ty::MultiWriter, ..) => {
                Err(at.error("E205", "bind a multi-writer to a local with :="))
            }
            Self::StreamBorrow(Ty::Scanner, ..) => {
                Err(at.error("E205", "bind a scanner to a local with :="))
            }
            Self::StreamBorrow(Ty::Logger, ..) => {
                Err(at.error("E205", "bind a logger to a local with :="))
            }
            Self::StreamBorrow(..) => Err(at.error("E205", "bind a hex dumper to a local with :=")),
            Self::Void => Err(at
                .error("E102", "this call returns no value")
                .help("use the call as a statement or call a function that returns a value")),
        }
    }
}

// Resolve ambiguous signatures before lowering callers. A call may appear
// before the function body and the caller cannot choose an origin for it.
pub(super) fn check_origins(f: &frontend::Function) -> Result<()> {
    let mut inputs = f.args.iter().filter(|p| p.mode != Mode::Value);
    if let (Some(first), Some(second)) = (inputs.next(), inputs.next()) {
        return Err(f
            .at
            .error("E205", "a returned view needs exactly one borrowed input")
            .note(
                first.at,
                format!("borrowed input '{}' declared here", first.name),
            )
            .note(
                second.at,
                format!("another borrowed input '{}' declared here", second.name),
            )
            .help("borrow from a single input or return an owned value"));
    }
    Ok(())
}

impl Builder<'_> {
    // A literal lent through a call has a static descriptor. It never
    // needs release and cannot be used to evade the input-origin rule.
    pub(super) fn static_text(&mut self, text: String, at: Span) -> Place {
        let slot = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::String,
            mode: Mode::Shared,
        });
        self.emit(at, Action::StaticText(slot, text));
        Place::local(slot)
    }

    pub(super) fn slice(
        &mut self,
        name: String,
        low: Option<Box<Expr>>,
        high: Option<Box<Expr>>,
        mode: Mode,
        at: Span,
    ) -> Result<(Place, ViewKind, Option<Temp>)> {
        let slot = self.slot(&name, at)?;
        let kind = match self.out.locals[slot].ty {
            Ty::Buffer(element) => ViewKind::Buffer(element),
            Ty::String if mode == Mode::Shared => ViewKind::Text,
            Ty::String => {
                return Err(at
                    .error("E202", "string bytes are immutable")
                    .help("omit '&mut' or copy the bytes into a writable []byte"))
            }
            _ => return Err(at.error("E102", "a view needs a buffer or a string")),
        };
        if mode == Mode::Unique && self.out.locals[slot].mode == Mode::Shared {
            return Err(at
                .error(
                    "E203",
                    "cannot borrow a writable subrange from a shared buffer",
                )
                .note(
                    self.out.locals[slot].at,
                    "this binding grants read-only access",
                )
                .help("borrow the owner exclusively or clone the shared view before writing"));
        }
        let source = Place::local(slot);
        if low.is_none() && high.is_none() {
            return Ok((source, kind, None));
        }
        // Evaluate each written bound exactly once, from left to right.
        let lower = if let Some(value) = low {
            let pos = value.at;
            (self.wide_integer(*value)?, pos)
        } else {
            (Operand::Literal(0), at)
        };
        let upper = if let Some(value) = high {
            let pos = value.at;
            (self.wide_integer(*value)?, pos)
        } else {
            let t = self.temp();
            self.emit(at, Action::Length(t, slot, false));
            (Operand::Temp(t), at)
        };
        let result = self.temp();
        self.emit(at, Action::Slice(result, slot, lower, upper));
        Ok((source, kind, Some(result)))
    }

    // Go's len and cap evaluate a call once, even when the result length
    // is known. Only a fresh owner needs cleanup after the measurement.
    pub(super) fn measure(
        &mut self,
        expr: Expr,
        capacity: bool,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        if !capacity {
            if let Some(text) = self.table.text(&expr) {
                return Ok((Operand::Literal(text.len() as i64), Ty::INT));
            }
        }
        let pos = expr.at;
        let mut cleanup = None;
        let slot = match expr.kind {
            Value::Read(path) if self.timer_source(&path).is_some() => {
                let (value, ty) = self.timer_output(self.timer_source(&path).unwrap(), pos);
                let owner = self.temporary_owner(value, ty, at);
                cleanup = Some(owner);
                owner.slot
            }
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => self.slot(&name, at)?,
            Value::Read(
                path @ Path {
                    part: Part::Field(_),
                    ..
                },
            ) => {
                let p = self.place(path, pos, true)?;
                let kind = self.out.ty(p);
                if !matches!(kind, Ty::Buffer(_) | Ty::Owners(_, None) | Ty::String) {
                    return Err(at.error("E102", "expected a string or slice field"));
                }
                self.inline_view(p, kind, None, Mode::Shared, pos)
            }
            Value::View(..) => self.view_slot(expr, at)?,
            Value::Call(..)
            | Value::Binary(Op::Add, ..)
            | Value::Array(..)
            | Value::Buffer(..)
            | Value::Make(..)
            | Value::NewOwners(..)
            | Value::Owners(..)
            | Value::MakeMap(..)
            | Value::MakeChannel(..)
            | Value::Receive(..) => {
                let result = match expr.kind {
                    Value::Call(recv, name, args) if !builtin(&name) || recv.is_some() => {
                        self.call(recv, name, args, pos)?
                    }
                    _ => {
                        let (value, ty) = self.value(expr)?;
                        CallResult::Value(value, ty)
                    }
                };
                match result {
                    CallResult::View {
                        source,
                        kind,
                        descriptor,
                    } => self.inline_view(source, kind.ty(), Some(descriptor), Mode::Shared, pos),
                    CallResult::Value(
                        value,
                        ty @ (Ty::String
                        | Ty::Buffer(_)
                        | Ty::Owners(..)
                        | Ty::Map(_)
                        | Ty::Channel(_)),
                    ) => {
                        let owner = self.temporary_owner(value, ty, at);
                        cleanup = Some(owner);
                        owner.slot
                    }
                    CallResult::Value(_, Ty::Array(n, _)) => {
                        return Ok((Operand::Literal(n as i64), Ty::INT))
                    }
                    _ => {
                        return Err(at.error(
                            "E102",
                            "expected a single array, slice, string, map or channel",
                        ))
                    }
                }
            }
            _ => return Err(at.error("E102", "expected an array, buffer or view")),
        };
        let result = match self.out.locals[slot].ty {
            Ty::Array(n, _) | Ty::Owners(_, Some(n)) => Operand::Literal(n as i64),
            Ty::Map(_) if capacity => return Err(at.error("E102", "cap is undefined for maps")),
            Ty::String if capacity => return Err(at.error("E102", "cap is undefined for strings")),
            Ty::Owners(..) | Ty::Buffer(_) | Ty::Map(_) | Ty::String | Ty::Channel(_) => {
                let t = self.temp();
                self.emit(at, Action::Length(t, slot, capacity));
                Operand::Temp(t)
            }
            _ => return Err(at.error("E102", "expected array or buffer")),
        };
        if let Some(owner) = cleanup {
            self.emit(at, Action::Release(owner));
        }
        Ok((result, Ty::INT))
    }

    // An inline view must participate in last-use analysis just like a named
    // reference. An anonymous local has no source-level name or cleanup duty.
    pub(super) fn view_argument(&mut self, expr: Expr, expected: Ty) -> Result<Argument> {
        let pos = expr.at;
        let slot = self.view_slot(expr, pos)?;
        if self.out.locals[slot].ty != expected {
            return Err(pos.error("E102", "borrowed type does not match parameter"));
        }
        Ok(Argument::Borrow(Place::local(slot), false, pos))
    }

    pub(super) fn view_slot(&mut self, expr: Expr, at: Span) -> Result<Slot> {
        let (source, kind, descriptor) = match expr.kind {
            Value::Call(recv, name, args) => {
                let result = self.call(recv, name, args, expr.at)?;
                let CallResult::View{source,kind,descriptor}=result else{
                    return Err(at.error("E102","expected a borrowed buffer or string result"))
                };
                (source, kind, Some(descriptor))
            }
            Value::View(name, low, high, Mode::Shared) => {
                self.slice(name, low, high, Mode::Shared, expr.at)?
            }
            Value::View(..) => {
                return Err(expr
                    .at
                    .error("E102", "expected a shared view")
                    .help("omit '&mut' when passing a slice for reading"))
            }
            _ => return Err(at.error("E205", "expected a shared buffer view")),
        };
        Ok(self.inline_view(source, kind.ty(), descriptor, Mode::Shared, at))
    }

    pub(super) fn inline_view(
        &mut self,
        source: Place,
        ty: Ty,
        descriptor: Option<Temp>,
        mode: Mode,
        at: Span,
    ) -> Slot {
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty,
            mode,
        });
        self.emit(at, Action::Bind(s, source, descriptor));
        s
    }

    // A call in source position can lend a buffer or return an owned
    // string. Evaluate it once, then keep that loan or owner for copy.
    pub(super) fn copy_source(
        &mut self,
        expr: Expr,
        dst: Ty,
        strings: &mut Vec<Place>,
    ) -> Result<(Argument, Ty)> {
        let at = expr.at;
        let borrowed = |slot| Argument::Borrow(Place::local(slot), false, at);
        let expr = self.table.resolve_text(expr);
        let (arg, ty) = match expr.kind {
            Value::Text(text) => (Argument::StaticString(text), Ty::String),
            Value::Call(recv, name, args) => match self.call(recv, name, args, at)? {
                CallResult::Value(value, Ty::String) => {
                    let p = self.temporary_string(value, at);
                    strings.push(p);
                    (Argument::Borrow(p, false, at), Ty::String)
                }
                CallResult::View {
                    source,
                    kind,
                    descriptor,
                } => {
                    let slot =
                        self.inline_view(source, kind.ty(), Some(descriptor), Mode::Shared, at);
                    (borrowed(slot), kind.ty())
                }
                _ => {
                    return Err(at
                        .error("E102", "copy expects a shared buffer view or a string")
                        .help("bind an owned buffer to a local before copying from it"))
                }
            },
            Value::View(..) => {
                let slot = self.view_slot(expr, at)?;
                (borrowed(slot), self.out.locals[slot].ty)
            }
            _ => self.borrow_argument(expr, Mode::Shared, None, false)?,
        };
        if ty != dst && !(dst == Ty::Buffer(Element::Byte) && ty == Ty::String) {
            let expected = if dst == Ty::Buffer(Element::Byte) {
                "[]byte or string"
            } else {
                "[]int"
            };
            return Err(at.error(
                "E102",
                format!(
                    "copy expects {expected} as its source, got '{}'",
                    self.type_name(ty)
                ),
            ));
        }
        Ok((arg, ty))
    }

    pub(super) fn return_view(
        &mut self,
        expr: Option<Expr>,
        kind: ViewKind,
        at: Span,
    ) -> Result<()> {
        let expr = expr.ok_or_else(|| at.error("E103", "missing borrowed result"))?;
        let s = match expr.kind {
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => self.slot(&name, at)?,
            Value::Read(
                path @ Path {
                    part: Part::Field(_),
                    ..
                },
            ) => {
                let p = self.place(path, expr.at, true)?;
                let ty = self.out.ty(p);
                if ty != kind.ty() {
                    return Err(expr.at.error("E103", "borrowed result field type mismatch"));
                }
                self.inline_view(p, ty, None, Mode::Shared, expr.at)
            }
            Value::View(..) | Value::Call(..) => self.view_slot(expr, at)?,
            _ => return Err(at.error("E205", "return a view of one borrowed input")),
        };
        if self.out.locals[s].ty != kind.ty() {
            return Err(at.error("E103", "borrowed result element type mismatch"));
        }
        // Walk backwards through dominating, single-assignment reference
        // bindings. The root must be the sole borrowed parameter.
        let mut root = s;
        for inst in self.out.code.iter().rev() {
            if let Action::Bind(dst, p, _) | Action::Interface(dst, p, _) = inst.op {
                if dst == root {
                    root = p.slot
                }
            }
        }
        if root >= self.out.params && self.out.locals[root].name.is_empty() {
            return Err(at
                .error("E205", "a returned view must borrow from an input")
                .note(
                    self.out.locals[root].at,
                    "this view originates in the function body",
                )
                .help("return an owned value or borrow from a parameter"));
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
                .help("return an owned value or borrow from one input that survives the call"));
        }
        if self.out.locals[..self.out.params]
            .iter()
            .filter(|p| p.mode != Mode::Value)
            .count()
            != 1
        {
            return Err(at.error("E205", "a returned view needs exactly one borrowed input"));
        }
        self.finish(at);
        self.emit(at, Action::ReturnView(s));
        Ok(())
    }
}
