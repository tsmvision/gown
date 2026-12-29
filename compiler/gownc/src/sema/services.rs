//! Contracts for host packages with callbacks. Only code pointers can be
//! retained. No environment or reference from the registration site escapes.
use super::*;

impl Table {
    fn register(&mut self, name: &str, args: &[(Mode, Ty)], ret: &[Ty]) {
        self.functions.insert(
            name.into(),
            Signature {
                args: args.to_vec(),
                ret: ret.to_vec(),
            },
        );
    }

    pub(super) fn sql_signatures(&mut self) {
        use Mode::*;
        use Ty::*;
        self.types.insert("sql.DB".into(), Database);
        self.register("sql.OpenTest", &[(Value, Driver)], &[Database]);
        self.register(
            "sql.DB.QueryRowContext",
            &[
                (Shared, Database),
                (Shared, Context),
                (Shared, String),
                (Value, Int),
            ],
            &[Row],
        );
        self.register("sql.Row.Scan", &[(Value, Row), (Unique, String)], &[Error]);
    }

    pub(super) fn http_signatures(&mut self) {
        use Mode::*;
        use Ty::*;
        self.types.insert("http.ServeMux".into(), Mux);
        self.register("http.NewServeMux", &[], &[Mux]);
        self.register(
            "http.ServeMux.HandleFunc",
            &[(Unique, Mux), (Value, RoutePattern), (Value, Handler)],
            &[],
        );
        self.register("http.ResponseWriter.Header", &[(Unique, Writer)], &[Header]);
        self.register(
            "http.ResponseWriter.WriteHeader",
            &[(Unique, Writer), (Value, Int)],
            &[],
        );
        self.register(
            "http.Header.Set",
            &[(Unique, Header), (Value, HeaderName), (Shared, String)],
            &[],
        );
        self.register(
            "http.Request.PathValue",
            &[(Shared, Request), (Shared, String)],
            &[String],
        );
        self.register(
            "io.WriteString",
            &[(Unique, Writer), (Shared, String)],
            &[Int, Error],
        );
        self.register(
            "httptest.Serve",
            &[(Shared, Mux), (Shared, String), (Shared, String)],
            &[Int, String, String],
        );
    }

    pub(super) fn parameter(&self, p: &frontend::Param) -> Result<(Mode, Ty)> {
        if let Type::Named(n) = &p.ty {
            if n == "io.Reader" && self.packages.contains("io") {
                if p.mode != Mode::Unique {
                    return Err(p.at.error("E102", "io.Reader parameters require &mut"));
                }
                return Ok((Mode::Unique, Ty::Reader));
            }
            if self.packages.contains("http") {
                let ty = match n.as_str() {
                    "http.ResponseWriter" => Some(Ty::Writer),
                    "http.Request" => Some(Ty::Request),
                    _ => None,
                };
                if let Some(ty) = ty {
                    if p.mode == Mode::Value {
                        return Err(p.at.error(
                            "E205",
                            format!("{n} must be borrowed for the duration of a request"),
                        ));
                    }
                    return Ok((p.mode, ty));
                }
            }
        }
        Ok((p.mode, self.resolve(&p.ty, p.at)?))
    }

    pub(super) fn callback(&self, arg: Expr, kind: Ty) -> Result<Argument> {
        let at = arg.at;
        let name = match arg.kind {
            Value::Function(n)
            | Value::Read(Path {
                name: n,
                part: Part::Whole,
            }) => n,
            _ => {
                return Err(at.error(
                    "E102",
                    "expected a function name or a noncapturing function literal",
                ))
            }
        };
        let sig = self
            .functions
            .get(&name)
            .ok_or_else(|| at.error("E101", format!("unknown callback '{name}'")))?;
        let (expected, message) = match kind {
            Ty::Driver => (
                Signature {
                    args: vec![
                        (Mode::Shared, Ty::Context),
                        (Mode::Shared, Ty::String),
                        (Mode::Value, Ty::Int),
                    ],
                    ret: vec![Ty::String, Ty::Error],
                },
                "func(ctx &context.Context, query &string, id int64) (string, error)",
            ),
            Ty::Handler => (
                Signature {
                    args: vec![(Mode::Unique, Ty::Writer), (Mode::Unique, Ty::Request)],
                    ret: vec![],
                },
                "func(w &mut http.ResponseWriter, r &mut http.Request)",
            ),
            _ => unreachable!(),
        };
        if sig.args != expected.args || sig.ret != expected.ret {
            return Err(at.error(
                "E102",
                format!("callback '{name}' must have signature {message}"),
            ));
        }
        Ok(Argument::Function(name))
    }
}

impl Builder<'_> {
    pub(super) fn bind_header(
        &mut self,
        name: String,
        source: Place,
        pointer: Temp,
        at: Span,
    ) -> Result<()> {
        let dst = self.declare(name, Ty::Header, Mode::Unique, at)?;
        self.emit(at, Action::Bind(dst, source, Some(pointer)));
        Ok(())
    }

    // Give a chained receiver an unspellable local so the outer call goes
    // through the same mode checks and lifetime tracking as a named receiver.
    pub(super) fn chained(&mut self, inner: Expr) -> Result<String> {
        let Value::Call(recv, method, args) = inner.kind else {
            return Err(inner.at.error("E102", "expected a call before the method selector"));
        };
        let result = self.call(recv, method, args, inner.at)?;
        let name = format!("$receiver{}", self.out.locals.len());
        match result {
            CallResult::Header(src, ptr) => self.bind_header(name.clone(), src, ptr, inner.at)?,
            CallResult::Value(value, Ty::Row) => {
                let slot = self.declare(name.clone(), Ty::Row, Mode::Value, inner.at)?;
                self.emit(inner.at, Action::Store(Place::local(slot), value));
            }
            _ => {
                return Err(inner.at.error(
                    "E102",
                    "bind this result to a local before calling a method",
                ))
            }
        }
        Ok(name)
    }

    pub(super) fn temporary_string(&mut self, value: Operand, at: Span) -> Place {
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            name: String::new(),
            at,
            ty: Ty::String,
            mode: Mode::Value,
        });
        let p = Place::local(s);
        self.emit(at, Action::Store(p, value));
        p
    }
}

pub(super) fn literal(arg: Expr, ty: Ty) -> Result<Argument> {
    let Value::Text(text) = arg.kind else {
        return Err(arg.at.error("E102", "expected a string literal"));
    };
    if ty == Ty::HeaderName {
        if !text.eq_ignore_ascii_case("Content-Type") {
            return Err(arg.at.error(
                "E102",
                "the offline recorder supports only the Content-Type header",
            ));
        }
    } else if !valid_route(&text) {
        return Err(arg
            .at
            .error(
                "E102",
                "expected METHOD /path with at most one {name} segment",
            )
            .help("use a route such as GET /items/{key}"));
    }
    Ok(Argument::StaticString(text))
}

fn valid_route(pattern: &str) -> bool {
    let Some((method, path)) = pattern.split_once(' ') else {return false};
    if method.is_empty()
        || !method.bytes().all(|b| b.is_ascii_uppercase())
        || !path.starts_with('/')
    {
        return false;
    }
    let mut parameter = false;
    for segment in path.split('/') {
        if let Some(name) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if parameter
                || name.is_empty()
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return false;
            }
            parameter = true;
        } else if segment
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "{}?#".contains(c))
        {
            return false;
        }
    }
    true
}
