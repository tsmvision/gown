//! Callback contracts. Host packages retain only static code pointers.
//! User callback parameters may be invoked or forwarded during a call.
use super::*;

impl frontend::CallbackType {
    pub(super) fn uses(&self, parameter: &str) -> bool {
        let Self::Scalar { inputs, result } = self else { return false };
        inputs.iter().any(|(name, _)| name == parameter) || result.as_deref() == Some(parameter)
    }

    pub(super) fn specialize(&mut self, parameter: &str, scalar: &str) {
        let Self::Scalar { inputs, result } = self else { return };
        for name in inputs.iter_mut().map(|(name, _)| name).chain(result) {
            if name == parameter {
                scalar.clone_into(name);
            }
        }
    }

    pub(super) fn resolve(&self) -> Result<Ty> {
        use crate::{Callback, Scalar};
        let (inputs, result) = match self {
            Self::TextMapper => return Ok(Ty::Callback(Callback::TextMapper)),
            Self::ByteMapper => return Ok(Ty::Callback(Callback::ByteMapper)),
            Self::Scalar { inputs, result } => (inputs, result),
        };
        let scalar = |name: &str| match name {
            "int" => Some(Scalar::Integer(Integer::Int)),
            "uint32" => Some(Scalar::Integer(Integer::Uint32)),
            "bool" => Some(Scalar::Bool),
            _ => None,
        };
        let mut parameters = [None; Callback::MAX_INPUTS];
        for ((name, at), input) in inputs.iter().zip(&mut parameters) {
            *input = Some(scalar(name).ok_or_else(|| {
                at.error(
                    "E102",
                    format!("callback input '{name}' must be int, uint32 or bool"),
                )
            })?);
        }
        let output = result
            .as_deref()
            .map(|name| scalar(name).expect("callback results have already been specialized"));
        Ok(Ty::Callback(Callback::Scalar { parameters, output }))
    }
}

impl Table {
    pub(super) fn register(&mut self, name: &str, args: &[(Mode, Ty)], ret: &[Ty]) {
        self.functions.insert(
            name.into(),
            Signature {
                args: args.to_vec(),
                ret: ret.to_vec(),
            },
        );
    }

    pub(super) fn decimal_primitives(&mut self) {
        let fp = Ty::Float(Float::F64);
        let int = (Mode::Value, Ty::INT);
        self.register("readDecimal", &[(Mode::Shared, Ty::String), int], &[fp]);
        let word = Integer::Uint64.ty();
        let u = (Mode::Value, word);
        self.register("decimalBits", &[(Mode::Value, fp), int], &[word]);
        self.register("mul64", &[u, u], &[word, word]);
        self.register("decimalPower", &[int], &[word, word]);
        self.register(
            "finishDecimal",
            &[(Mode::Value, Ty::Buffer(Element::Byte))],
            &[Ty::String],
        );
        self.register(
            "printDecimal",
            &[(Mode::Value, fp), int, int],
            &[Ty::String],
        );
    }
    pub(super) fn atomic_signatures(&mut self) {
        use crate::atomic::Atomic;
        let ptr = Ty::Atomic(Atomic::Pointer);
        self.types.insert(Atomic::Pointer.name().into(), ptr);
        let counter = Ty::Atomic(Atomic::Int64);
        let write = (Mode::Unique, ptr);
        let new = (Mode::Unique, counter);
        let old = (Mode::Shared, counter);
        let result = &[counter, Ty::Bool];
        for method in [true, false] {
            let symbol = |op: &str| {
                if method {
                    format!("atomic.Pointer.{op}")
                } else {
                    format!("atomic.{op}Pointer")
                }
            };
            self.register(&symbol("Load"), &[(Mode::Shared, ptr)], result);
            self.register(&symbol("Store"), &[write, new], &[]);
            self.register(&symbol("Swap"), &[write, new], result);
            self.register(&symbol("CompareAndSwap"), &[write, old, new], &[Ty::Bool]);
        }
        let cell = Ty::Atomic(Atomic::Value);
        self.types.insert(Atomic::Value.name().into(), cell);
        let write = (Mode::Unique, cell);
        let int = (Mode::Value, Ty::INT);
        let pair = &[Ty::INT, Ty::Bool];
        self.register("atomic.Value.Load", &[(Mode::Shared, cell)], pair);
        self.register("atomic.Value.Store", &[write, int], &[]);
        self.register("atomic.Value.Swap", &[write, int], pair);
        self.register(
            "atomic.Value.CompareAndSwap",
            &[write, int, int],
            &[Ty::Bool],
        );
        self.register("internal.atomicValueInit", &[write, int], &[Ty::Bool]);
        for kind in Atomic::SCALARS {
            let receiver = Ty::Atomic(kind);
            self.types.insert(kind.name().into(), receiver);
            let scalar = kind.scalar();
            kind.operations(|name, op, method| {
                let place = if method { receiver } else { scalar };
                let mode = if op == "Load" {
                    Mode::Shared
                } else {
                    Mode::Unique
                };
                let mut args = vec![(mode, place)];
                if op != "Load" {
                    args.push((Mode::Value, scalar));
                }
                if op == "CompareAndSwap" {
                    args.push((Mode::Value, scalar));
                }
                let output = [if op == "CompareAndSwap" {
                    Ty::Bool
                } else {
                    scalar
                }];
                self.register(&name, &args, if op == "Store" { &[] } else { &output });
            });
        }
    }

    pub(super) fn sync_signatures(&mut self) {
        self.types.insert("sync.Locker".into(), interfaces::LOCKER);
        self.types.insert("sync.Pool".into(), Ty::SyncPool);
        let pool = (Mode::Unique, Ty::SyncPool);
        let bytes = Ty::Buffer(Element::Byte);
        self.register("sync.Pool.Get", &[pool], &[bytes]);
        self.register("sync.Pool.Put", &[pool, (Mode::Value, bytes)], &[]);
        self.register("sync.Pool.New", &[(Mode::Shared, Ty::SyncPool)], &[bytes]);
        self.types.insert("sync.Map".into(), Ty::SyncMap);
        let read = (Mode::Shared, Ty::SyncMap);
        let write = (Mode::Unique, Ty::SyncMap);
        let int = (Mode::Value, Ty::INT);
        let pair = &[Ty::INT, Ty::Bool];
        self.register("sync.Map.Load", &[read, int], pair);
        self.register("sync.Map.Store", &[write, int, int], &[]);
        self.register("sync.Map.Clear", &[write], &[]);
        self.register("sync.Map.Delete", &[write, int], &[]);
        self.register("sync.Map.LoadAndDelete", &[write, int], pair);
        self.register("sync.Map.LoadOrStore", &[write, int, int], pair);
        self.register("sync.Map.Swap", &[write, int, int], pair);
        self.register(
            "sync.Map.CompareAndSwap",
            &[write, int, int, int],
            &[Ty::Bool],
        );
        self.register("sync.Map.CompareAndDelete", &[write, int, int], &[Ty::Bool]);
        self.types.insert("sync.Cond".into(), Ty::Cond);
        self.register("sync.Cond.Wait", &[(Mode::Unique, Ty::Cond)], &[]);
        for method in ["Signal", "Broadcast"] {
            self.register(
                &format!("sync.Cond.{method}"),
                &[(Mode::Shared, Ty::Cond)],
                &[],
            );
        }
        for method in ["Lock", "Unlock"] {
            self.register(
                &format!("sync.condLocker.{method}"),
                &[(Mode::Unique, Ty::CondLocker)],
                &[],
            );
        }
        self.types.insert("sync.Once".into(), Ty::Once);
        self.types.insert("sync.Mutex".into(), Ty::Mutex);
        self.types.insert("sync.RWMutex".into(), Ty::RwMutex);
        for (name, kind) in [
            ("Mutex", Ty::Mutex),
            ("RWMutex", Ty::RwMutex),
            ("rlocker", Ty::ReadLocker),
        ] {
            let owner = (Mode::Unique, kind);
            for method in ["Lock", "Unlock"] {
                self.register(&format!("sync.{name}.{method}"), &[owner], &[]);
            }
            if kind != Ty::ReadLocker {
                self.register(&format!("sync.{name}.TryLock"), &[owner], &[Ty::Bool]);
            }
        }
        let rw = (Mode::Unique, Ty::RwMutex);
        self.register("sync.RWMutex.RLock", &[rw], &[]);
        self.register("sync.RWMutex.RUnlock", &[rw], &[]);
        self.register("sync.RWMutex.TryRLock", &[rw], &[Ty::Bool]);
        self.register("sync.RWMutex.RLocker", &[rw], &[Ty::ReadLocker]);
        self.types.insert("sync.WaitGroup".into(), Ty::WaitGroup);
        let owner = (Mode::Unique, Ty::WaitGroup);
        self.register("sync.WaitGroup.Add", &[owner, (Mode::Value, Ty::INT)], &[]);
        self.register("sync.WaitGroup.Done", &[owner], &[]);
        self.register("sync.WaitGroup.Wait", &[(Mode::Shared, Ty::WaitGroup)], &[]);
    }

    pub(super) fn net_signatures(&mut self) {
        use Mode::{Shared, Unique, Value};
        use Ty::{Conn, Context, Error, Instant, Listener};
        let text = (Shared, Ty::String);
        let ctx = (Shared, Context);
        let listener = (Unique, Listener);
        let conn = (Unique, Conn);
        let when = (Value, Instant);
        self.types.insert("net.Listener".into(), Listener);
        self.types.insert("net.Conn".into(), Conn);
        self.register("net.Listen", &[text, text], &[Listener, Error]);
        self.register("net.Dial", &[text, text], &[Conn, Error]);
        self.register("net.DialContext", &[ctx, text, text], &[Conn, Error]);
        self.register("net.Listener.Addr", &[(Shared, Listener)], &[Ty::String]);
        self.register("net.Listener.Accept", &[listener], &[Conn, Error]);
        self.register(
            "net.Listener.AcceptContext",
            &[listener, ctx],
            &[Conn, Error],
        );
        self.register("net.Listener.SetDeadline", &[listener, when], &[Error]);
        self.register("net.Listener.Close", &[(Value, Listener)], &[Error]);
        self.register("net.Conn.Close", &[(Value, Conn)], &[Error]);
        for method in ["SetDeadline", "SetReadDeadline", "SetWriteDeadline"] {
            self.register(&format!("net.Conn.{method}"), &[conn, when], &[Error]);
        }
        for (method, mut sig) in [
            ("Read", resources::read_signature(Conn)),
            ("Write", resources::write_signature(Conn)),
        ] {
            self.functions
                .insert(format!("net.Conn.{method}"), sig.clone());
            sig.args.insert(1, ctx);
            self.functions
                .insert(format!("net.Conn.{method}Context"), sig);
        }
    }

    pub(super) fn context_signatures(&mut self) {
        use Ty::*;
        let signal = Channel(crate::Channel {
            message: crate::Message::Signal,
            direction: crate::Direction::Receive,
        });
        self.types.insert("context.Context".into(), Context);
        self.types.insert("context.CancelFunc".into(), Cancel);
        self.types
            .insert("context.CancelCauseFunc".into(), CancelCause);
        self.register("context.Background", &[], &[Context]);
        self.register("context.TODO", &[], &[Context]);
        let parent = (Mode::Value, Context);
        let error = (Mode::Value, Ty::Error);
        self.register("context.Cause", &[(Mode::Shared, Context)], &[Ty::Error]);
        self.register(
            "context.WithCancelCause",
            &[parent],
            &[Context, CancelCause],
        );
        self.register(
            "context.WithDeadlineCause",
            &[parent, (Mode::Value, Instant), error],
            &[Context, Cancel],
        );
        self.register(
            "context.WithTimeoutCause",
            &[parent, (Mode::Value, Ty::INT), error],
            &[Context, Cancel],
        );
        let key = (Mode::Value, Ty::INT);
        self.register(
            "context.WithDeadline",
            &[parent, (Mode::Value, Instant)],
            &[Context, Cancel],
        );
        self.register(
            "context.Context.Deadline",
            &[(Mode::Shared, Context)],
            &[Instant, Ty::Bool],
        );
        self.register("context.WithoutCancel", &[parent], &[Context]);
        self.register("context.WithValue", &[parent, key, key], &[Context]);
        self.register(
            "context.Context.Value",
            &[(Mode::Shared, Context), key],
            &[Ty::INT, Ty::Bool],
        );
        self.register(
            "context.WithCancel",
            &[(Mode::Value, Context)],
            &[Context, Cancel],
        );
        self.register(
            "context.WithTimeout",
            &[(Mode::Value, Context), (Mode::Value, Ty::INT)],
            &[Context, Cancel],
        );
        self.register(
            "context.Context.Done",
            &[(Mode::Shared, Context)],
            &[signal],
        );
        self.register("context.Context.Err", &[(Mode::Shared, Context)], &[Error]);
    }

    pub(super) fn time_signatures(&mut self, at: Span) {
        let duration = (Mode::Value, Ty::INT);
        for (name, kind, returns) in [
            ("Timer", Ty::Timer, &[Ty::Bool][..]),
            ("Ticker", Ty::Ticker, &[][..]),
        ] {
            self.types.insert(format!("time.{name}"), kind);
            self.register(&format!("time.New{name}"), &[duration], &[kind]);
            let owner = (Mode::Unique, kind);
            self.register(&format!("time.{name}.Stop"), &[owner], returns);
            self.register(&format!("time.{name}.Reset"), &[owner, duration], returns);
        }
        self.types.insert("time.Location".into(), Ty::Location);
        for (name, value) in [("UTC", 0), ("Local", -1)] {
            self.constants.insert(
                format!("time.{name}"),
                constants::Constant {
                    value,
                    ty: Ty::Location,
                    at,
                },
            );
        }
        self.types.insert("time.Time".into(), Ty::Instant);
        self.types.insert("time.Duration".into(), Ty::INT);
        self.types.insert("time.Month".into(), Ty::INT);
        self.types.insert("time.Weekday".into(), Ty::INT);
        self.register("time.Duration", &[(Mode::Value, Ty::INT)], &[Ty::INT]);
        self.register("time.Now", &[], &[Ty::Instant]);
        self.register(
            "time.Time.Add",
            &[(Mode::Shared, Ty::Instant), (Mode::Value, Ty::INT)],
            &[Ty::Instant],
        );
        // Layouts from go1.27.5 src/time/format.go.
        // Copyright 2010 The Go Authors. See src/slices/LICENSE and PATENTS.
        for (name, layout) in [
            ("Layout", "01/02 03:04:05PM '06 -0700"),
            ("DateTime", "2006-01-02 15:04:05"),
            ("DateOnly", "2006-01-02"),
            ("TimeOnly", "15:04:05"),
            ("ANSIC", "Mon Jan _2 15:04:05 2006"),
            ("UnixDate", "Mon Jan _2 15:04:05 MST 2006"),
            ("RubyDate", "Mon Jan 02 15:04:05 -0700 2006"),
            ("RFC822", "02 Jan 06 15:04 MST"),
            ("RFC822Z", "02 Jan 06 15:04 -0700"),
            ("RFC850", "Monday, 02-Jan-06 15:04:05 MST"),
            ("RFC1123", "Mon, 02 Jan 2006 15:04:05 MST"),
            ("RFC1123Z", "Mon, 02 Jan 2006 15:04:05 -0700"),
            ("RFC3339", "2006-01-02T15:04:05Z07:00"),
            ("RFC3339Nano", "2006-01-02T15:04:05.999999999Z07:00"),
            ("Kitchen", "3:04PM"),
            ("Stamp", "Jan _2 15:04:05"),
            ("StampMilli", "Jan _2 15:04:05.000"),
            ("StampMicro", "Jan _2 15:04:05.000000"),
            ("StampNano", "Jan _2 15:04:05.000000000"),
        ] {
            self.text_constants
                .insert(format!("time.{name}"), (layout, at));
        }
        for (unit, value) in [
            ("January", 1),
            ("February", 2),
            ("March", 3),
            ("April", 4),
            ("May", 5),
            ("June", 6),
            ("July", 7),
            ("August", 8),
            ("September", 9),
            ("October", 10),
            ("November", 11),
            ("December", 12),
            ("Sunday", 0),
            ("Monday", 1),
            ("Tuesday", 2),
            ("Wednesday", 3),
            ("Thursday", 4),
            ("Friday", 5),
            ("Saturday", 6),
            ("Nanosecond", 1),
            ("Microsecond", 1_000),
            ("Millisecond", 1_000_000),
            ("Second", 1_000_000_000),
            ("Minute", 60_000_000_000),
            ("Hour", 3_600_000_000_000),
        ] {
            self.constants.insert(
                format!("time.{unit}"),
                constants::Constant {
                    value,
                    ty: Ty::INT,
                    at,
                },
            );
        }
    }

    pub(super) fn sql_signatures(&mut self) {
        use Mode::*;
        use Ty::*;
        self.types.insert("sql.DB".into(), Database);
        self.types.insert("sql.Result".into(), SqlResult);
        self.register("sql.OpenTest", &[(Value, Driver)], &[Database]);
        self.register(
            "sql.OpenTest.exec",
            &[(Value, Driver), (Value, ExecDriver)],
            &[Database],
        );
        self.register(
            "sql.DB.Exec",
            &[
                (Shared, Database),
                (Shared, String),
                (Value, Buffer(Element::Int)),
            ],
            &[SqlResult, Error],
        );
        self.variadic.insert("sql.DB.Exec".into());
        for op in ["RowsAffected", "LastInsertId"] {
            self.register(
                &format!("sql.Result.{op}"),
                &[(Shared, SqlResult)],
                &[Ty::INT, Error],
            );
        }
        self.register(
            "sql.DB.QueryRowContext",
            &[
                (Shared, Database),
                (Shared, Context),
                (Shared, String),
                (Value, Ty::INT),
            ],
            &[Row],
        );
        self.register("sql.Row.Scan", &[(Value, Row), (Unique, String)], &[Error]);
    }

    pub(super) fn http_signatures(&mut self) {
        use Mode::*;
        use Ty::*;
        self.types.insert("http.ServeMux".into(), Mux);
        self.types.insert("http.Server".into(), Server);
        let server = (Shared, Server);
        let ctx = (Shared, Context);
        let text = (Shared, String);
        let response = [Ty::INT, String, String, Error];
        self.register("http.NewServer", &[(Value, Mux)], &[Server]);
        self.register(
            "http.Server.Serve",
            &[(Value, Server), (Value, Listener)],
            &[Error],
        );
        self.register("http.Server.Shutdown", &[server, ctx], &[Error]);
        self.register("http.Server.Active", &[server], &[Ty::INT]);
        self.register("http.Get", &[text, text], &response);
        self.register(
            "http.GetContext",
            &[(Value, Context), text, text],
            &response,
        );
        self.register("http.NewServeMux", &[], &[Mux]);
        self.register(
            "http.ServeMux.Handle",
            &[(Unique, Mux), text, text, text],
            &[],
        );
        self.register(
            "http.ServeMux.HandleFunc",
            &[(Unique, Mux), (Value, RoutePattern), (Value, Handler)],
            &[],
        );
        self.register(
            "http.Redirect",
            &[(Unique, Writer), (Shared, Request), text, (Value, Ty::INT)],
            &[],
        );
        self.register("http.ResponseWriter.Header", &[(Unique, Writer)], &[Header]);
        self.register(
            "http.ResponseWriter.WriteHeader",
            &[(Unique, Writer), (Value, Ty::INT)],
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
            "http.writeString",
            &[(Unique, Writer), (Shared, String)],
            &[Ty::INT, Error],
        );
        self.register(
            "httptest.Serve",
            &[(Shared, Mux), (Shared, String), (Shared, String)],
            &[Ty::INT, String, String],
        );
    }

    // A local package with the same basename cannot supply this type.
    pub(super) fn walk_callback(&self, name: &str) -> Option<Ty> {
        let record = match name {
            "WalkDirFunc" if self.bundled_fs => "DirEntry",
            "fs.WalkDirFunc" => "fs.DirEntry",
            _ => return None,
        };
        let &Ty::OwnedRecord(id, layout) = self.types.get(record)? else { return None };
        Some(Ty::Callback(crate::Callback::WalkDir(id, layout)))
    }

    pub(super) fn parameter(&self, p: &frontend::Param) -> Result<(Mode, Ty)> {
        if matches!(
            p.ty,
            Type::Callback(frontend::CallbackType::TextMapper | frontend::CallbackType::ByteMapper)
        ) {
            self.require_alloc(p.at)?;
        }
        if matches!(p.ty, Type::Channel(..)) && p.mode != Mode::Value {
            return Err(p.at.error(
                "E102",
                "pass a channel by value and restrict its direction in the type",
            ));
        }
        if matches!(p.ty, Type::Callback(..)) && p.mode != Mode::Value {
            return Err(p.at.error(
                "E102",
                "a callback parameter already holds a function pointer",
            ));
        }
        if let Type::Named(n) = &p.ty {
            let qualified = self.qualified(n, p.at)?;
            if let Some(ty) = self.walk_callback(&qualified) {
                if p.mode != Mode::Value {
                    return Err(p
                        .at
                        .error("E102", "pass fs.WalkDirFunc as a callback parameter"));
                }
                return Ok((Mode::Value, ty));
            }
            if let Some(
                &ty @ (Ty::BufferedReader
                | Ty::BufferedWriter
                | Ty::CsvReader
                | Ty::CsvWriter
                | Ty::TabWriter
                | Ty::TarReader
                | Ty::TarWriter
                | Ty::ZipWriter
                | Ty::LzwReader
                | Ty::LzwWriter
                | Ty::FlateReader(_)
                | Ty::FlateWriter(_)
                | Ty::GobEncoder
                | Ty::GobDecoder),
            ) = self.types.get(qualified.as_ref())
            {
                if p.mode == Mode::Value {
                    return Err(p
                        .at
                        .error("E205", format!("{n} parameters require & or &mut")));
                }
                return Ok((p.mode, ty));
            }
            if self.types.get(qualified.as_ref()) == Some(&Ty::OffsetWriter) {
                if p.mode != Mode::Unique {
                    return Err(p.at.error("E205", format!("{n} parameters require &mut")));
                }
                return Ok((Mode::Unique, Ty::OffsetWriter));
            }
            if let Some(&ty @ Ty::Interface(id)) = self.types.get(qualified.as_ref()) {
                if (id < resources::IO_INTERFACES.len() || ty == interfaces::LOCKER)
                    && ty != Ty::READER_AT
                    && p.mode != Mode::Unique
                {
                    return Err(p.at.error("E102", format!("{n} parameters require &mut")));
                }
                if p.mode == Mode::Value {
                    return Err(p
                        .at
                        .error("E205", format!("interface '{n}' must borrow its receiver"))
                        .help("declare &T for reads or &mut T for updates"));
                }
                return Ok((p.mode, ty));
            }
            let ty = match qualified.as_ref() {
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
        Ok((p.mode, self.resolve(&p.ty, p.at)?))
    }
}

impl From<crate::Callback> for Signature {
    fn from(callback: crate::Callback) -> Self {
        match callback {
            crate::Callback::Scalar { parameters, output } => Self {
                args: parameters
                    .into_iter()
                    .flatten()
                    .map(|input| (Mode::Value, input.ty()))
                    .collect(),
                ret: output.into_iter().map(crate::Scalar::ty).collect(),
            },
            crate::Callback::TextMapper => Self {
                args: vec![(Mode::Shared, Ty::String)],
                ret: vec![Ty::String],
            },
            crate::Callback::ByteMapper => Self {
                args: vec![(Mode::Shared, Ty::Buffer(Element::Byte))],
                ret: vec![Ty::Buffer(Element::Byte)],
            },
            crate::Callback::WalkDir(id, layout) => Self {
                args: vec![
                    (Mode::Shared, Ty::String),
                    (Mode::Shared, Ty::OwnedRecord(id, layout)),
                    (Mode::Value, Ty::Error),
                ],
                ret: vec![Ty::Error],
            },
        }
    }
}

impl Builder<'_> {
    fn callback_input(&self, (mode, ty): (Mode, Ty)) -> String {
        let prefix = match mode {
            Mode::Value => "",
            Mode::Shared => "&",
            Mode::Unique => "&mut ",
        };
        format!("{prefix}{}", self.type_name(ty))
    }

    fn callback_result(&self, results: &[Ty]) -> String {
        match results {
            [] => "none".into(),
            [ty] => self.type_name(*ty),
            many => format!(
                "({})",
                many.iter()
                    .map(|&t| self.type_name(t))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    fn callback_help(&self, expected: &Signature, actual: &Signature) -> String {
        let count = expected.args.len();
        if count != actual.args.len() {
            let noun = if count == 1 { "input" } else { "inputs" };
            let scalar = if expected
                .args
                .iter()
                .all(|(mode, ty)| *mode == Mode::Value && (ty.is_integer() || *ty == Ty::Bool))
            {
                "scalar "
            } else {
                ""
            };
            return format!(
                "use a callback with {count} {scalar}{noun}, found {}",
                actual.args.len()
            );
        }
        for (i, (&want, &got)) in expected.args.iter().zip(&actual.args).enumerate() {
            if want != got {
                return format!(
                    "callback input {} requires '{}', found '{}'",
                    i + 1,
                    self.callback_input(want),
                    self.callback_input(got)
                );
            }
        }
        format!(
            "expected callback result '{}', found '{}'",
            self.callback_result(&expected.ret),
            self.callback_result(&actual.ret)
        )
    }

    fn callback(&self, arg: Expr, kind: Ty, explicit: Option<(String, Span)>) -> Result<Argument> {
        let callback_signature;
        let (expected, message) = match kind {
            Ty::Callback(callback) => {
                callback_signature = callback.to_string();
                (Signature::from(callback), callback_signature.as_str())
            }
            Ty::ExecDriver => (
                Signature {
                    args: vec![
                        (Mode::Shared, Ty::String),
                        (Mode::Shared, Ty::Buffer(Element::Int)),
                    ],
                    ret: vec![Ty::INT, Ty::INT, Ty::Error],
                },
                "func(query &string, args &[]int) (int64, int64, error)",
            ),
            Ty::Driver => (
                Signature {
                    args: vec![
                        (Mode::Shared, Ty::Context),
                        (Mode::Shared, Ty::String),
                        (Mode::Value, Ty::INT),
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
        self.static_callback(arg, expected, message, explicit)
    }

    pub(super) fn pool_literal(
        &mut self,
        items: Vec<(String, Span, Expr)>,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        let slot = self.begin_literal(Ty::SyncPool, at);
        let mut seen = None;
        for (key, pos, value) in items {
            if key != "New" {
                return Err(pos.error("E101", format!("unknown sync.Pool field '{key}'")));
            }
            if let Some(first) = seen {
                return Err(pos
                    .error("E102", "duplicate Pool.New initializer")
                    .note(first, "first initializer here"));
            }
            seen = Some(pos);
            self.set_pool_factory(Argument::Borrow(Place::local(slot), true, pos), value, pos)?;
        }
        Ok((self.finish_literal(slot, at), Ty::SyncPool))
    }

    pub(super) fn pool_factory(&mut self, owner: String, value: Expr, at: Span) -> Result<()> {
        let recv = Expr {
            at,
            kind: Value::Read(Path {
                name: owner,
                part: Part::Whole,
            }),
        };
        let (receiver, _) = self.borrow_argument(recv, Mode::Unique, Some(Ty::SyncPool), true)?;
        self.set_pool_factory(receiver, value, at)
    }

    fn set_pool_factory(&mut self, receiver: Argument, value: Expr, at: Span) -> Result<()> {
        let mut args = vec![receiver];
        let op = if matches!(value.kind, Value::Nil) {
            "sync.poolClear"
        } else {
            if let Value::Read(Path {
                name,
                part: Part::Whole,
            }) = &value.kind
            {
                if self.vars.contains_key(name) {
                    return Err(value
                        .at
                        .error("E102", "Pool.New needs a function returning []byte"));
                }
            }
            let signature = Signature {
                args: vec![],
                ret: vec![Ty::Buffer(Element::Byte)],
            };
            args.push(self.static_callback(value, signature, "func() []byte", None)?);
            "sync.poolSet"
        };
        self.emit(at, Action::Call(vec![], op.into(), args));
        Ok(())
    }

    pub(super) fn static_callback(
        &self,
        arg: Expr,
        expected: Signature,
        message: &str,
        explicit: Option<(String, Span)>,
    ) -> Result<Argument> {
        let at = arg.at;
        let mut source_name = None;
        let imported = matches!(
            &arg.kind,
            Value::Read(Path {
                part: Part::Field(_),
                ..
            })
        );
        let name = match arg.kind {
            Value::Read(Path {
                name: alias,
                part: Part::Field(member),
            }) => {
                let Some(package) = self.table.package(&alias) else {
                    return Err(at.error("E101", format!("unknown package qualifier '{alias}'"))
                        .help("use a function declared in this file or an imported package"));
                };
                let symbol = format!("{package}.{member}");
                let exported = self.table.generics.contains_key(&symbol)
                    || self.table.function_sites.contains_key(&symbol);
                if !exported {
                    return Err(at
                        .error("E101", format!("no exported callback '{alias}.{member}'"))
                        .help("pass a public function with a matching signature from an imported package"));
                }
                source_name = Some(format!("{alias}.{member}"));
                symbol
            }
            Value::Function(n) => {
                source_name = Some("function literal".to_owned());
                n
            }
            Value::Read(Path {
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
        if name == "main" {
            return Err(at
                .error("E102", "the main entry point cannot serve as a callback")
                .help("declare a separate function with the same parameter list"));
        }
        let display = source_name.as_deref().unwrap_or(&name);
        let mismatch = |spelling: &str| {
            at.error(
                "E102",
                format!("callback '{spelling}' must have signature {message}"),
            )
        };
        if let Some(generic) = self.table.generics.get(&name) {
            let spelling = if let Some((kind, type_at)) = &explicit {
                if !generic.types.contains(&kind.as_str()) {
                    return Err(type_at
                        .error(
                            "E102",
                            format!("'{kind}' violates the type constraint of '{display}'"),
                        )
                        .note(
                            generic.at,
                            format!("allowed types are {}", generic.types.join(" | ")),
                        ));
                }
                format!("{display}[{kind}]")
            } else {
                display.to_owned()
            };
            // Never fall back to a different instance after an explicit
            // choice. Both forms must match every input mode and result.
            let mut candidates = Vec::new();
            for &kind in &generic.types {
                if matches!(&explicit, Some((selected, _)) if selected != kind) {
                    continue;
                }
                let symbol = format!("{name}.{kind}");
                let sig = &self.table.functions[&symbol];
                if sig == &expected {
                    return Ok(Argument::Function(symbol));
                }
                candidates.push((kind, sig));
            }
            // Only format the differences after all eligible instances fail.
            let reasons = candidates
                .into_iter()
                .map(|(kind, sig)| {
                    let difference = self.callback_help(&expected, sig);
                    format!("{display}[{kind}] {difference}")
                })
                .collect::<Vec<_>>();

            return Err(mismatch(&spelling)
                .note(
                    generic.at,
                    format!("allowed types are {}", generic.types.join(" | ")),
                )
                .help(reasons.join(". ")));
        }
        let sig = self
            .table
            .functions
            .get(&name)
            .ok_or_else(|| at.error("E101", format!("unknown callback '{display}'")))?;
        if let Some((_, type_at)) = explicit {
            return Err(type_at.error("E102", format!("'{display}' has no type parameter")));
        }
        if sig != &expected {
            let mut error = mismatch(display).help(self.callback_help(&expected, sig));
            if let Some(&site) = self.table.function_sites.get(&name) {
                let inputs = sig
                    .args
                    .iter()
                    .map(|&arg| self.callback_input(arg))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut signature = format!("func({inputs})");
                if !sig.ret.is_empty() {
                    signature.push(' ');
                    signature.push_str(&self.callback_result(&sig.ret));
                }
                let origin = if imported { "imported" } else { "declared" };
                error = error.note(site, format!("{origin} here as {signature}"));
            }
            return Err(error);
        }
        Ok(Argument::Function(name))
    }
    // Signature matching is side-effect free. Leave fixed arguments,
    // including calls and borrows, for the usual left-to-right pass.
    pub(super) fn infer_callbacks(
        &self,
        generic: &Generic,
        name: &str,
        display: &str,
        args: &[Expr],
        at: Span,
    ) -> Result<&'static str> {
        let Inference::Callbacks(sites) = &generic.inference else { unreachable!() };
        let mut candidates = generic.types.clone();
        let mut narrowed = None;
        for &i in sites {
            let Some(arg) = args.get(i) else {
                return Err(at.error("E102", format!("type inference needs argument {}", i + 1)));
            };
            let mut failures = Vec::new();
            candidates.retain(|kind| {
                let parameter = self.table.functions[&format!("{name}.{kind}")].args[i].1;
                match self.callback_argument(arg.clone(), parameter) {
                    Ok(_) => true,
                    Err(error) => {
                        failures.push((parameter, error));
                        false
                    }
                }
            });
            if candidates.is_empty() {
                // Preserve unknown identifiers, invalid type arguments and
                // a precise signature diagnostic once a type is selected.
                if failures.iter().all(|(_, error)| error == &failures[0].1) {
                    let mut error = failures.remove(0).1;
                    if let Some(previous) = narrowed {
                        error = error.note(
                            previous,
                            "the earlier callback narrowed the type argument here",
                        );
                    }
                    return Err(error);
                }
                let signatures = failures
                    .iter()
                    .map(|(ty, _)| self.type_name(*ty))
                    .collect::<Vec<_>>()
                    .join(" or ");
                return Err(arg
                    .at
                    .error(
                        "E102",
                        format!(
                            "callback argument {} matches no instance of '{display}'",
                            i + 1
                        ),
                    )
                    .note(
                        generic.at,
                        format!("allowed types are {}", generic.types.join(" | ")),
                    )
                    .help(format!("expected {signatures}")));
            }
            if !failures.is_empty() {
                narrowed = Some(arg.at);
            }
        }
        if let [kind] = candidates.as_slice() {
            return Ok(*kind);
        }
        Err(at
            .error(
                "E102",
                format!(
                    "cannot infer '{}' for '{display}' from these callbacks",
                    generic.parameter
                ),
            )
            .note(
                generic.at,
                format!("matching types are {}", candidates.join(" | ")),
            )
            .help(format!(
                "specify a type argument such as {display}[{}]",
                candidates[0]
            )))
    }

    pub(super) fn callback_argument(&self, mut arg: Expr, ty: Ty) -> Result<Argument> {
        let explicit = match arg.kind {
            Value::Instance(path, kind, at) => {
                arg.kind = Value::Read(*path);
                Some((self.forwarded_type(&kind).unwrap_or(&kind).to_owned(), at))
            }
            Value::Read(Path {
                ref name,
                part: Part::Index(ref index),
            }) if self.table.generics.contains_key(name) => {
                // Only a generic callback in a specialized body can use
                // the enclosing parameter in place of a concrete type.
                let Value::Read(Path {name: parameter, part: Part::Whole}) = &index.kind else {
                    return Err(index.at.error("E102","expected a scalar type argument"));
                };
                let Some(kind) = self.forwarded_type(parameter) else {
                    return Err(index.at.error("E102","expected a scalar type or the current function's type parameter"));
                };
                let explicit = Some((kind.to_owned(), index.at));
                arg.kind = Value::Read(Path {
                    name: name.clone(),
                    part: Part::Whole,
                });
                explicit
            }
            _ => None,
        };
        if let Value::Read(Path {
            name,
            part: Part::Whole,
        }) = &arg.kind
        {
            if let Some(slot) = self.bound_slot(name) {
                if explicit.is_some() {
                    return Err(arg
                        .at
                        .error("E102", "a bound method already has a fixed signature"));
                }
                return self.method_callback(slot, ty, arg.at);
            }
            if let Some(&slot) = self.vars.get(name) {
                let local = &self.out.locals[slot];
                if let Some((_, at)) = explicit {
                    return Err(at
                        .error("E102", format!("'{name}' has no type parameter"))
                        .note(local.at, "the parameter or local is declared here"));
                }
                if let (Ty::Callback(expected), Ty::Callback(actual)) = (ty, local.ty) {
                    if actual == expected {
                        return Ok(Argument::Forward(slot, arg.at));
                    }
                    return Err(arg
                        .at
                        .error(
                            "E102",
                            format!("callback '{name}' must have signature {expected}"),
                        )
                        .note(local.at, format!("declared here as {actual}"))
                        .help(self.callback_help(&expected.into(), &actual.into())));
                }
                return Err(arg
                    .at
                    .error("E102", format!("'{name}' is not a matching callback"))
                    .note(local.at, "the parameter or local is declared here"));
            }
        }
        self.callback(arg, ty, explicit)
    }

    // A condition retains the underlying lock instead of storing a
    // reference to an interface or an enclosing stack slot.
    pub(super) fn new_cond(
        &mut self,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "bind a condition before scheduling work"));
        }
        if args.len() != 1 {
            return Err(at.error("E102", "sync.NewCond expects one mutable lock"));
        }
        let (lock, kind) = self.borrow_argument(args.pop().unwrap(), Mode::Unique, None, false)?;
        let symbol = match kind {
            Ty::Mutex | Ty::RwMutex => "sync.NewCond",
            Ty::ReadLocker => "sync.newReadCond",
            Ty::CondLocker => "sync.newLinkedCond",
            Ty::Interface(_) => {
                return Err(at
                    .error("E205", "a condition cannot retain a borrowed interface")
                    .help("pass a concrete Mutex, RWMutex or read adapter"))
            }
            _ => {
                return Err(at.error(
                    "E102",
                    "sync.NewCond requires a Mutex, RWMutex or a retained lock adapter",
                ))
            }
        };
        let t = self.temp();
        self.emit(
            at,
            Action::Call(vec![(t, Ty::Cond)], symbol.into(), vec![lock]),
        );
        Ok(CallResult::Value(Operand::Temp(t), Ty::Cond))
    }

    pub(super) fn cond_field(&self, path: &Path) -> Option<Slot> {
        if !matches!(&path.part,Part::Field(name) if name=="L") {
            return None;
        }
        let slot = *self.vars.get(&path.name)?;
        (self.out.locals[slot].ty == Ty::Cond).then_some(slot)
    }

    pub(super) fn cond_lock_argument(&self, slot: Slot, at: Span) -> Result<Argument> {
        let local = &self.out.locals[slot];
        if local.mode == Mode::Shared {
            return Err(at
                .error("E203", self.shared_write_message(slot))
                .note(local.at, "read-only condition access starts here"));
        }
        Ok(Argument::Borrow(Place::local(slot), true, at))
    }

    pub(super) fn cond_locker_method(
        &mut self,
        slot: Slot,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(name, "Lock" | "Unlock") {
            return Err(at.error("E101", format!("sync.Locker has no method '{name}'")));
        }
        if !args.is_empty() {
            return Err(at.error("E102", format!("sync.Locker.{name} takes no arguments")));
        }
        let symbol = format!("sync.condLocker.{name}");
        let operands = vec![self.cond_lock_argument(slot, at)?];
        match site {
            CallSite::Go(start) => {
                return Err(start.error(
                    "E207",
                    "capture the condition in a worker before using its lock",
                ))
            }
            CallSite::Defer if name == "Unlock" => {
                let t = self.temp();
                self.emit(
                    at,
                    Action::Call(vec![(t, Ty::CondLocker)], "sync.share".into(), operands),
                );
                let held = self.defer_local(Operand::Temp(t), Ty::CondLocker, at)?;
                self.defer_call(symbol, vec![Argument::Borrow(held, true, at)], &[], at)?;
            }
            CallSite::Defer => {
                return Err(at.error("E206", "acquire the lock before deferring Unlock"))
            }
            CallSite::Direct => self.emit(at, Action::Call(vec![], symbol, operands)),
        }
        Ok(CallResult::Void)
    }

    pub(super) fn invoke(
        &mut self,
        slot: Slot,
        args: Vec<Expr>,
        at: Span,
        detached: Option<Span>,
    ) -> Result<CallResult> {
        let local = &self.out.locals[slot];
        let Ty::Callback(callback) = local.ty else { unreachable!() };
        let signature = Signature::from(callback);
        let count = signature.args.len();
        if args.len() != count {
            let noun = if count == 1 { "argument" } else { "arguments" };
            return Err(at
                .error(
                    "E102",
                    format!(
                        "callback '{}' expects {count} {noun}, got {}",
                        local.name,
                        args.len()
                    ),
                )
                .note(local.at, format!("declared here as {callback}")));
        }
        // Materialize each argument exactly once, in source order.
        let mut operands = Vec::with_capacity(count);
        let mut temporary_strings = Vec::new();
        for (arg, (mode, ty)) in args.into_iter().zip(signature.args) {
            let pos = arg.at;
            let operand = if mode == Mode::Value {
                Argument::Value(self.expected(arg, ty)?, ty, pos)
            } else if (mode, ty) == (Mode::Shared, Ty::String) {
                self.text_parameter(arg, false, false, &mut temporary_strings)?
            } else if mode == Mode::Shared && matches!(arg.kind, Value::Call(..) | Value::View(..))
            {
                self.view_argument(arg, ty)?
            } else {
                self.borrow_argument(arg, mode, Some(ty), false)?.0
            };
            operands.push(operand);
        }
        if let Some(start) = detached {
            let name = self.out.locals[slot].name.clone();
            self.emit(
                start,
                Action::Detached(name, vec![Argument::Forward(slot, at)]),
            );
            return Ok(CallResult::Void);
        }
        let dst = signature.ret.first().map(|&ty| (self.temp(), ty));
        self.emit(at, Action::Invoke(dst, slot, operands));
        for p in temporary_strings.into_iter().rev() {
            self.emit(at, Action::Release(p));
        }
        Ok(match dst {
            Some((t, ty)) => CallResult::Value(Operand::Temp(t), ty),
            None => CallResult::Void,
        })
    }

    // go1.0.1 database/sql/convert.go subsetTypeArgs and
    // database/sql/driver/types.go defaultConverter.ConvertValue. A uint64
    // has the same 64 bits as an int but needs a range check at the boundary.
    pub(super) fn sql_argument(
        &mut self,
        arg: Expr,
        index: usize,
        failure: &mut Operand,
    ) -> Result<Operand> {
        let pos = arg.at;
        let (v, ty) = self.value(arg)?;
        if ty != Integer::Uint64.ty() {
            return self.widen(v, ty, pos);
        }
        let t = self.temp();
        let message = format!("sql: converting argument #{}'s type: uint64 values with high bit set are not supported", index+1);
        self.emit(
            pos,
            Action::Call(
                vec![(t, Ty::Error)],
                "sql.checkArgument".into(),
                vec![
                    Argument::Value(*failure, Ty::Error, pos),
                    Argument::Value(v, ty, pos),
                    Argument::Text(message),
                ],
            ),
        );
        *failure = Operand::Temp(t);
        Ok(v)
    }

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
        self.temporary_owner(value, Ty::String, at)
    }

    pub(super) fn temporary_owner(&mut self, value: Operand, ty: Ty, at: Span) -> Place {
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            name: String::new(),
            at,
            ty,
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
