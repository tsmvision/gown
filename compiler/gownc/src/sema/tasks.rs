// Copyright 2011 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
// See ../llvm/scheduler/LICENSE and PATENTS for the escape-flow adaptation.

//! A worker literal is specialized in its enclosing scope. Captures are
//! additional by-value parameters in first-use order, never frame pointers.
use super::*;
use std::collections::VecDeque;

// Synchronous initializers and Range callbacks can implicitly borrow
// outer values. Its reference arguments retain the original source syntax.
#[derive(Default)]
pub(super) struct Environment {
    pub(super) locals: Vec<Local>,
    pub(super) direct: HashSet<Slot>,
}

enum Destination {
    Worker,
    Callback(Temp, AfterTrigger),
    Once(Temp, Ty),
}

struct PendingWorker {
    literal: frontend::Function,
    captures: Environment,
    name: String,
}

#[derive(Default)]
pub(super) struct Tasks {
    literals: HashMap<String, frontend::Function>,
    pending: VecDeque<PendingWorker>,
    pub(super) once_results: Vec<Vec<Ty>>,
    pub(super) captured: HashSet<String>,
    pub(super) generated: Vec<Function>,
    pub(super) adapters: methods::Adapters,
}

impl Tasks {
    pub(super) fn new(functions: &[frontend::Function]) -> Self {
        let literals = functions
            .iter()
            .filter(|f| f.name.starts_with("literal."))
            .map(|f| (f.name.clone(), f.clone()))
            .collect();
        Self {
            literals,
            ..Self::default()
        }
    }

    fn free_names(&self, literal: &frontend::Function) -> Vec<(String, Span)> {
        let mut free = Free {
            literals: &self.literals,
            bound: Vec::new(),
            names: Vec::new(),
            seen: HashSet::new(),
        };
        free.function(literal);
        free.names
    }

    // Drain each enclosing function's workers before visiting the next
    // declaration. Nested launches never recursively enter the MIR builder.
    pub(super) fn lower_workers(&mut self, table: &Table) -> Result<()> {
        while let Some(worker) = self.pending.pop_front() {
            let body = lower_body(
                worker.literal,
                table,
                self,
                worker.captures,
                Some(worker.name),
            )?;
            self.generated.push(body);
        }
        Ok(())
    }
}

impl Builder<'_> {
    // Each API requires a checked, zero-argument Gown function. A name
    // denotes an actual declaration, never an enclosing frame pointer.
    fn zero_arg_function(
        &self,
        arg: Expr,
        results: usize,
        invalid: impl Fn(Span) -> crate::Diagnostic,
    ) -> Result<String> {
        let target = match arg.kind {
            Value::Function(n) => n,
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) if !self.vars.contains_key(&name) => name,
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if !self.vars.contains_key(&name) && self.table.package(&name).is_some() => self
                .table
                .qualified(&format!("{name}.{field}"), arg.at)?
                .into_owned(),
            _ => return Err(invalid(arg.at)),
        };
        let sig = self
            .table
            .functions
            .get(&target)
            .ok_or_else(|| arg.at.error("E101", "unknown worker function"))?;
        if !sig.args.is_empty() || sig.ret.len() != results || !self.table.workers.contains(&target)
        {
            return Err(invalid(arg.at));
        }
        Ok(target)
    }

    pub(super) fn after_func(
        &mut self,
        context: bool,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        let (name, arg, ty) = if context {
            ("context.AfterFunc", "a context.Context", Ty::ContextStop)
        } else {
            ("time.AfterFunc", "a duration", Ty::Timer)
        };
        match site {
            CallSite::Go(start) => {
                return Err(
                    start.error("E207", format!("{name} already starts an independent task"))
                )
            }
            CallSite::Defer => {
                return Err(at.error(
                    "E206",
                    "schedule the callback before deferring its stop operation",
                ))
            }
            CallSite::Direct => (),
        }
        let invalid = |pos: Span| {
            pos.error(
                "E102",
                format!("{name} requires {arg} and a Gown function with signature func()"),
            )
        };
        if args.len() != 2 {
            return Err(invalid(at));
        }
        let callback = args.pop().unwrap();
        let input = args.pop().unwrap();
        let trigger = if context {
            AfterTrigger::Cancellation(self.expected(input, Ty::Context)?)
        } else {
            AfterTrigger::Timer(self.expected(input, Ty::INT)?)
        };
        let target = self.zero_arg_function(callback, 0, invalid)?;
        let result = self.temp();
        if target.starts_with("literal.") {
            self.worker_literal(
                target,
                vec![],
                at,
                None,
                Destination::Callback(result, trigger),
            )?;
        } else {
            self.emit(at, Action::AfterFunc(result, trigger, target, vec![]));
        }
        Ok(CallResult::Value(Operand::Temp(result), ty))
    }

    pub(super) fn stop_context_callback(
        &mut self,
        slot: Slot,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !args.is_empty() {
            return Err(at.error(
                "E102",
                "a context.AfterFunc stop function takes no arguments",
            ));
        }
        let name = "context.stopAfter";
        if let CallSite::Go(start) = site {
            return Err(start.error("E303", "call the stop function directly or inside a worker"));
        }
        if let CallSite::Defer = site {
            let value = self.load(Place::local(slot), at);
            let holder = self.defer_local(value, Ty::ContextStop, at)?;
            self.deferred.push((
                Deferred::Call(
                    name.into(),
                    vec![Argument::Borrow(holder, false, at)],
                    vec![Ty::Bool],
                ),
                at,
            ));
            return Ok(CallResult::Void);
        }
        let t = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(t, Ty::Bool)],
                name.into(),
                vec![Argument::Borrow(Place::local(slot), false, at)],
            ),
        );
        Ok(CallResult::Value(Operand::Temp(t), Ty::Bool))
    }

    // Adapt Go's sync.Once.Do (src/sync/once.go). A synchronous call
    // keeps the borrow checker, deferred cleanup and normal return path
    // of the initializer intact. The winner alone borrows the captures.
    pub(super) fn once_do(
        &mut self,
        once: Slot,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        match site {
            CallSite::Go(start) => {
                return Err(start.error("E207", "launch a worker and call Once.Do inside it"))
            }
            CallSite::Defer => {
                return Err(at.error("E206", "call Once.Do synchronously before returning"))
            }
            CallSite::Direct => (),
        }
        if self.out.locals[once].mode == Mode::Shared {
            return Err(at.error("E203", self.shared_write_message(once)).note(
                self.out.locals[once].at,
                "Once.Do needs exclusive access to the receiver",
            ));
        }
        let invalid = |pos: Span| {
            pos.error(
                "E102",
                "Once.Do requires one Gown function with signature func()",
            )
        };
        if args.len() != 1 {
            return Err(invalid(at));
        }
        let arg = args.pop().unwrap();
        let owner = || vec![Argument::Borrow(Place::local(once), true, at)];
        let (won, run, done) = (self.temp(), self.label(), self.label());
        self.emit(
            at,
            Action::Call(vec![(won, Ty::Bool)], "sync.onceEnter".into(), owner()),
        );
        self.emit(at, Action::Branch(Operand::Temp(won), run, done));
        self.emit(at, Action::Label(run));
        let forwarded = match &arg.kind {
            Value::Read(Path {
                name,
                part: Part::Whole,
            }) => self.vars.get(name).copied(),
            _ => None,
        };
        if let Some(slot) = forwarded {
            match self.out.locals[slot].ty {
                Ty::OnceFn(id) if self.tasks.once_results[id].is_empty() => {
                    self.invoke_once(slot, id, vec![], at, CallSite::Direct)?;
                }
                Ty::Callback(callback) => {
                    let sig = Signature::from(callback);
                    if !sig.args.is_empty() || !sig.ret.is_empty() {
                        return Err(invalid(arg.at));
                    }
                    self.emit(at, Action::Invoke(None, slot, vec![]));
                }
                _ => return Err(invalid(arg.at)),
            }
        } else {
            let name = self.zero_arg_function(arg, 0, invalid)?;
            if name.starts_with("literal.") {
                self.call_sync_literal(Some(once), name, vec![], vec![], at)?;
            } else {
                self.emit(at, Action::Call(vec![], name, vec![]));
            }
        }
        self.emit(at, Action::Call(vec![], "sync.onceDone".into(), owner()));
        self.emit(at, Action::Jump(done));
        self.emit(at, Action::Label(done));
        Ok(CallResult::Void)
    }

    pub(super) fn call_sync_literal(
        &mut self,
        once: Option<Slot>,
        name: String,
        mut args: Vec<Argument>,
        dest: Vec<(Temp, Ty)>,
        at: Span,
    ) -> Result<()> {
        let literal = self.tasks.literals[&name].clone();
        self.tasks.captured.insert(name.clone());
        let mut captures = Environment::default();
        for (n, pos) in self.tasks.free_names(&literal) {
            let Some(&slot) = self.vars.get(&n) else {continue};
            if Some(slot) == once {
                return Err(pos
                    .error("E210", "an initializer cannot reenter its own sync.Once")
                    .note(at, "this call is waiting for the initializer to return"));
            }
            let local = &self.out.locals[slot];
            let (ty, mode) = (local.ty, local.mode);
            if matches!(ty, Ty::Callback(..) | Ty::Interface(_)) || self.bound_slot(&n).is_some() {
                return Err(pos
                    .error(
                        "E205",
                        format!("cannot capture '{n}' inside a synchronous callback"),
                    )
                    .help("call a named function or pass a func() parameter directly to Do"));
            }
            // Channels and other shared handles use their ordinary
            // retained parameter ABI. Everything else stays in the caller.
            let mode = if ty.shared_handle() && mode == Mode::Value {
                let x = self.load(Place::local(slot), pos);
                args.push(Argument::Value(x, ty, pos));
                Mode::Value
            } else {
                let loan = if mode == Mode::Value || self.direct_captures.contains(&slot) {
                    captures
                        .direct
                        .insert(literal.args.len() + captures.locals.len());
                    Mode::Unique
                } else {
                    mode
                };
                args.push(Argument::Borrow(
                    Place::local(slot),
                    loan == Mode::Unique,
                    pos,
                ));
                loan
            };
            captures.locals.push(Local {
                name: n,
                ty,
                mode,
                at: pos,
            });
        }
        let name = format!("{name}.{}", self.out.name);
        self.emit(at, Action::Call(dest, name.clone(), args));
        self.tasks.pending.push_back(PendingWorker {
            literal,
            captures,
            name,
        });
        Ok(())
    }

    // go1.27.5 src/sync/oncefunc.go. A wrapper owns the initializer's
    // captured arguments and a cache shared by every handle. Only plain
    // results can be read repeatedly without duplicating ownership.
    pub(super) fn once_function(
        &mut self,
        name: &str,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "bind the once function before invoking it"));
        }
        let (base, explicit) = name
            .split_once('.')
            .map_or((name, None), |(n, t)| (n, Some(t)));
        let count = match base {
            "OnceFunc" => 0,
            "OnceValue" => 1,
            "OnceValues" => 2,
            _ => unreachable!(),
        };
        let invalid = |pos: Span| {
            pos.error(
                "E102",
                format!("sync.{base} requires one func() with {count} result(s)"),
            )
        };
        if args.len() != 1 {
            return Err(invalid(at));
        }
        let arg = args.pop().unwrap();
        let target = self.zero_arg_function(arg, count, invalid)?;
        let results = self.table.functions[&target].ret.clone();
        for &ty in &results {
            if !matches!(
                ty,
                Ty::Number(_)
                    | Ty::Bool
                    | Ty::Float(_)
                    | Ty::Error
                    | Ty::Instant
                    | Ty::Location
                    | Ty::Signal
                    | Ty::Record(..)
                    | Ty::Array(..)
            ) {
                return Err(at.error("E205",format!("sync.{base} cannot repeatedly return '{}'",self.type_name(ty)))
                    .help("return a copyable result or use Once.Do to initialize an owner in its original scope"));
            }
        }
        if let Some(explicit) = explicit {
            let matches = |ty| {
                self.type_name(ty) == explicit
                    || crate::Integer::named(explicit).map(Ty::Number) == Some(ty)
            };
            if !matches!(results.as_slice(), &[ty] if matches(ty)) {
                return Err(at.error(
                    "E102",
                    format!("type argument does not match the result of sync.{base}"),
                ));
            }
        }
        let (value, kind) = self.wrap_once(target, results, at)?;
        Ok(CallResult::Value(value, kind))
    }

    pub(super) fn test_cleanup(
        &mut self,
        slot: Slot,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        match site {
            CallSite::Go(pos) => {
                return Err(pos.error("E207", "register testing.Cleanup on the calling test"))
            }
            CallSite::Defer => return Err(at.error("E206", "register testing.Cleanup directly")),
            CallSite::Direct => (),
        }
        self.available(slot, at)?;
        if self.out.locals[slot].mode == Mode::Shared {
            return Err(at.error("E203", self.shared_write_message(slot)));
        }
        let invalid = |pos: Span| {
            pos.error(
                "E102",
                "testing.Cleanup requires one function with signature func()",
            )
        };
        if args.len() != 1 {
            return Err(invalid(at));
        }
        let target = self.zero_arg_function(args.pop().unwrap(), 0, invalid)?;
        let (handle, ty) = self.wrap_once(target, vec![], at)?;
        let symbol = if Some(self.out.locals[slot].ty) == self.table.testing_tb {
            "internal.testing.pushTB"
        } else {
            "internal.testing.push"
        };
        self.emit(
            at,
            Action::Call(
                vec![],
                symbol.into(),
                vec![
                    Argument::Borrow(Place::local(slot), true, at),
                    Argument::Value(handle, ty, at),
                ],
            ),
        );
        Ok(CallResult::Void)
    }

    fn wrap_once(&mut self, target: String, results: Vec<Ty>, at: Span) -> Result<(Operand, Ty)> {
        // Intern the result signature so two different initializers with
        // the same result types can be assigned to the same local.
        let signatures = &mut self.tasks.once_results;
        let id = signatures
            .iter()
            .position(|r| *r == results)
            .unwrap_or_else(|| {
                signatures.push(results);
                signatures.len() - 1
            });
        let kind = Ty::OnceFn(id);
        let result = self.temp();
        if target.starts_with("literal.") {
            self.worker_literal(target, vec![], at, None, Destination::Once(result, kind))?;
        } else {
            self.emit(
                at,
                Action::Call(
                    vec![(result, kind)],
                    "sync.onceNew".into(),
                    vec![Argument::Function(target)],
                ),
            );
        }
        Ok((Operand::Temp(result), kind))
    }

    pub(super) fn invoke_once(
        &mut self,
        slot: Slot,
        id: usize,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !args.is_empty() {
            return Err(at.error("E102", "a once function takes no arguments"));
        }
        let results = self.tasks.once_results[id].clone();
        if let CallSite::Defer = site {
            return self.defer_once_function(slot, results, at);
        }
        let dest: Vec<_> = results.into_iter().map(|ty| (self.temp(), ty)).collect();
        if let CallSite::Go(start) = site {
            self.launch_once(slot, dest, start, None);
            return Ok(CallResult::Void);
        }
        self.emit(at, Self::once_call(slot, dest.clone(), at));
        Ok(match dest.as_slice() {
            [] => CallResult::Void,
            &[(t, ty)] => CallResult::Value(Operand::Temp(t), ty),
            _ => CallResult::Many(dest),
        })
    }

    fn once_call(slot: Slot, dest: Vec<(Temp, Ty)>, at: Span) -> Action {
        Action::Call(
            dest,
            "sync.onceRun".into(),
            vec![Argument::Borrow(Place::local(slot), false, at)],
        )
    }

    // A retained wrapper is always released before the optional group
    // ticket so Wait observes the end of the initializer's lifetime.
    fn launch_once(
        &mut self,
        slot: Slot,
        dest: Vec<(Temp, Ty)>,
        at: Span,
        group: Option<(Local, Temp)>,
    ) {
        let number = self.temp();
        let name = format!("once.launch.{}.{number}", self.out.name);
        let mut locals = vec![];
        let mut args = vec![];
        if let Some((guard, ticket)) = group {
            locals.push(guard);
            args.push((Operand::Temp(ticket), Ty::GroupTicket));
        }
        let ty = self.out.locals[slot].ty;
        args.push((self.load(Place::local(slot), at), ty));
        let mut code = vec![Instruction {
            at,
            op: Self::once_call(locals.len(), dest, at),
        }];
        locals.push(Local {
            name: "$once".into(),
            ty,
            mode: Mode::Value,
            at,
        });
        for i in (0..locals.len()).rev() {
            code.push(Instruction {
                at,
                op: Action::Release(Place::local(i)),
            });
        }
        code.push(Instruction {
            at,
            op: Action::Return(vec![]),
        });
        self.tasks.generated.push(Function {
            source: None,
            standard: None,
            record_fields: self.table.record_fields.clone(),
            name: name.clone(),
            linkage: Linkage::Internal,
            is_cleanup: false,
            ret: vec![],
            params: locals.len(),
            locals,
            code,
        });
        self.emit(at, Action::Launch(name, args));
    }

    pub(super) fn group_go(
        &mut self,
        group: Slot,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        match site {
            CallSite::Go(start) => {
                return Err(start.error(
                    "E207",
                    "launch through the group directly so registration precedes Wait",
                ))
            }
            CallSite::Defer => {
                return Err(at.error("E206", "start the worker before waiting for its group"))
            }
            CallSite::Direct => (),
        }
        if self.out.locals[group].mode == Mode::Shared {
            return Err(at.error("E202", self.shared_write_message(group)).note(
                self.out.locals[group].at,
                "read-only group access starts here",
            ));
        }
        let invalid = |pos: Span| {
            pos.error(
                "E102",
                "WaitGroup.Go requires one Gown function with signature func()",
            )
        };
        if args.len() != 1 {
            return Err(invalid(at));
        }
        let arg = args.pop().unwrap();
        // The first by-value parameter is released last, after deferred
        // calls, ordinary locals and all remaining captured owners.
        let guard = Local {
            name: "$group".into(),
            ty: Ty::GroupTicket,
            mode: Mode::Value,
            at,
        };
        let ticket = self.temp();
        self.emit(
            at,
            Action::Call(
                vec![(ticket, Ty::GroupTicket)],
                "sync.begin".into(),
                vec![Argument::Borrow(Place::local(group), true, at)],
            ),
        );
        if let Value::Read(Path {
            name,
            part: Part::Whole,
        }) = &arg.kind
        {
            if let Some(&slot) = self.vars.get(name) {
                if let Ty::OnceFn(id) = self.out.locals[slot].ty {
                    if !self.tasks.once_results[id].is_empty() {
                        return Err(invalid(arg.at));
                    }
                    self.launch_once(slot, vec![], at, Some((guard, ticket)));
                    return Ok(CallResult::Void);
                }
            }
        }
        let target = self.zero_arg_function(arg, 0, invalid)?;
        let values = vec![(Operand::Temp(ticket), Ty::GroupTicket)];
        if target.starts_with("literal.") {
            self.launch_literal(target, values, at, Some(guard))?;
        } else {
            let name = format!("group.{}.{}", self.out.name, ticket);
            let body = Function {
                source: None,
                standard: None,
                record_fields: self.table.record_fields.clone(),
                name: name.clone(),
                linkage: Linkage::Internal,
                is_cleanup: false,
                ret: vec![],
                params: 1,
                locals: vec![guard],
                code: vec![
                    Instruction {
                        at,
                        op: Action::Call(vec![], target, vec![]),
                    },
                    Instruction {
                        at,
                        op: Action::Release(Place::local(0)),
                    },
                    Instruction {
                        at,
                        op: Action::Return(vec![]),
                    },
                ],
            };
            self.emit(at, Action::Launch(name, values));
            self.tasks.generated.push(body);
        }
        Ok(CallResult::Void)
    }

    pub(super) fn launch_literal(
        &mut self,
        name: String,
        args: Vec<(Operand, Ty)>,
        at: Span,
        guard: Option<Local>,
    ) -> Result<()> {
        self.worker_literal(name, args, at, guard, Destination::Worker)
    }

    fn worker_literal(
        &mut self,
        name: String,
        mut args: Vec<(Operand, Ty)>,
        at: Span,
        guard: Option<Local>,
        destination: Destination,
    ) -> Result<()> {
        let literal = self.tasks.literals[&name].clone();
        self.tasks.captured.insert(name.clone());
        let mut captures: Vec<_> = guard.into_iter().collect();
        for (n, pos) in self.tasks.free_names(&literal) {
            if let Some(slot) = self.bound_slot(&n) {
                return Err(at.error("E207", format!("worker cannot retain the receiver of method value '{n}'"))
                    .note(self.out.locals[slot].at, "method receiver captured here")
                    .note(pos, "this use crosses the worker boundary")
                    .help("call the bound method synchronously or pass an independent owner to the worker"));
            }
            let Some(&slot) = self.vars.get(&n) else { continue };
            let local = &self.out.locals[slot];
            let ty = local.ty;
            if local.mode != Mode::Value
                || matches!(
                    ty,
                    Ty::Writer
                        | Ty::Request
                        | Ty::Header
                        | Ty::Callback(..)
                        | Ty::Interface(_)
                        | Ty::Scanner
                        | Ty::Logger
                        | Ty::BufferedReader
                        | Ty::BufferedWriter
                        | Ty::TabWriter
                        | Ty::TarReader
                        | Ty::TarWriter
                        | Ty::ZipWriter
                        | Ty::ZipEntry
                        | Ty::LzwReader
                        | Ty::Bzip2Reader
                        | Ty::FlateReader(_)
                        | Ty::LzwWriter
                        | Ty::FlateWriter(_)
                        | Ty::GobEncoder
                        | Ty::GobDecoder
                        | Ty::CsvReader
                        | Ty::CsvWriter
                        | Ty::HexDumper
                        | Ty::CodecWriter(_)
                        | Ty::CodecReader(_)
                        | Ty::StreamReader
                        | Ty::NopReader(_)
                        | Ty::MultiReader
                        | Ty::MultiWriter
                        | Ty::SectionReader
                        | Ty::OffsetWriter
                        | Ty::BytesReader
                        | Ty::StringReader
                )
            {
                let subject = match ty {
                    Ty::Writer => "response writer",
                    Ty::Request => "HTTP request",
                    Ty::Interface(_) => "interface borrow",
                    Ty::Callback(..) => "callback",
                    _ => "borrow",
                };
                if matches!(destination, Destination::Once(..)) {
                    return Err(at
                        .error(
                            "E207",
                            format!("stored callback could outlive captured {subject} '{n}'"),
                        )
                        .note(local.at, "binding belongs to the enclosing function")
                        .note(pos, "callback would keep this binding")
                        .help(
                            "move an independent value into the callback or pass a shared handle",
                        ));
                }
                return Err(at
                    .error(
                        "E207",
                        format!("worker could outlive captured {subject} '{n}'"),
                    )
                    .note(local.at, "binding belongs to the enclosing function")
                    .note(pos, "capture crosses the task boundary here")
                    .help("pass an independent value or keep this operation synchronous"));
            }
            // Reset may start a second invocation while the previous one is
            // still using its arguments. Only repeatable captures are safe.
            if matches!(
                destination,
                Destination::Callback(_, AfterTrigger::Timer(_))
            ) && ty.needs_release()
                && !ty.shared_handle()
            {
                return Err(at
                    .error(
                        "E207",
                        format!("time.AfterFunc cannot reuse captured owner '{n}'"),
                    )
                    .note(local.at, "this value has one owner")
                    .note(pos, "Reset can run the callback again before it returns")
                    .help(
                        "send values through a channel or create a new owner inside the callback",
                    ));
            }
            if matches!(
                ty,
                Ty::WaitGroup
                    | Ty::Mutex
                    | Ty::RwMutex
                    | Ty::ReadLocker
                    | Ty::Once
                    | Ty::Cond
                    | Ty::CondLocker
                    | Ty::SyncMap
                    | Ty::SyncPool
                    | Ty::Atomic(_)
            ) {
                // Retain the heap state while still in the parent. The
                // child never receives a pointer to the enclosing slot.
                let shared = self.temp();
                self.emit(
                    at,
                    Action::Call(
                        vec![(shared, ty)],
                        "sync.share".into(),
                        vec![Argument::Borrow(Place::local(slot), true, pos)],
                    ),
                );
                args.push((Operand::Temp(shared), ty));
                captures.push(Local {
                    name: n,
                    at: pos,
                    ty,
                    mode: Mode::Value,
                });
                continue;
            }
            if !matches!(ty, Ty::OnceFn(_)) && !ty.worker_value() {
                return Err(at
                    .error("E303", format!("'{n}' cannot be transferred to a worker"))
                    .note(pos, "used by this worker"));
            }
            captures.push(Local {
                name: n.clone(),
                at: pos,
                ty,
                mode: Mode::Value,
            });
            let path = Path {
                name: n,
                part: Part::Whole,
            };
            let (value, _) = self.value(Expr {
                at,
                kind: Value::Read(path),
            })?;
            args.push((value, ty));
        }
        // Any helpers synthesized inside this body must already see the
        // specialization. Renaming afterward leaves duplicate defer entries.
        let worker = format!("{name}.{}", self.out.name);
        match destination {
            Destination::Callback(result, delay) => {
                self.emit(at, Action::AfterFunc(result, delay, worker.clone(), args))
            }
            Destination::Worker => self.emit(at, Action::Launch(worker.clone(), args)),
            Destination::Once(result, kind) => {
                let mut values = vec![Argument::Function(worker.clone())];
                values.extend(args.into_iter().map(|(v, t)| Argument::Value(v, t, at)));
                self.emit(
                    at,
                    Action::Call(vec![(result, kind)], "sync.onceNew".into(), values),
                );
            }
        }
        self.tasks.pending.push_back(PendingWorker {
            literal,
            captures: Environment {
                locals: captures,
                ..Environment::default()
            },
            name: worker,
        });
        Ok(())
    }
}

// Walk lexical bindings, including short declarations in a clause or a
// loop header. A declaration takes effect only after its initializer.
struct Free<'a> {
    literals: &'a HashMap<String, frontend::Function>,
    bound: Vec<String>,
    names: Vec<(String, Span)>,
    seen: HashSet<String>,
}

impl Free<'_> {
    // Adapt go1.27.5 src/cmd/compile/internal/escape/escape.go flowClosure.
    // Trace each free use back to its binding through all enclosing
    // launches. Gown moves owners and rejects captured stack references.
    fn function(&mut self, f: &frontend::Function) {
        let mark = self.bound.len();
        self.bound.extend(f.args.iter().map(|p| p.name.clone()));
        self.bound
            .extend(f.result_names.iter().map(|(_, n)| n.clone()));
        self.block(&f.body);
        self.bound.truncate(mark);
    }
    fn use_name(&mut self, n: &str, at: Span) {
        if !self.bound.iter().any(|b| b == n) && self.seen.insert(n.into()) {
            self.names.push((n.into(), at));
        }
    }
    fn path(&mut self, p: &Path, at: Span) {
        self.use_name(&p.name, at);
        if let Part::Index(e) = &p.part {
            self.expr(e)
        }
    }
    fn expr(&mut self, e: &Expr) {
        use Value::*;
        match &e.kind {
            Read(p) | Address(p, _) | Layout(_, p) => self.path(p, e.at),
            View(n, lo, hi, _) => {
                self.use_name(n, e.at);
                for bound in lo.iter().chain(hi) {
                    self.expr(bound)
                }
            }
            Binary(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            Logical(_, args)
            | NewOwners(_, args)
            | Owners(_, args)
            | Make(_, args)
            | Buffer(_, args)
            | Array(_, _, args) => self.exprs(args),
            Not(inner)
            | Spread(inner)
            | Negative(inner)
            | FloatCast(_, inner)
            | Complement(inner)
            | Convert(_, inner)
            | Receive(inner) => self.expr(inner),
            Call(recv, n, args) => {
                match recv {
                    None => {
                        if let Some(child) = self.literals.get(n) {
                            self.function(child);
                        } else {
                            self.use_name(n, e.at);
                        }
                    }
                    Some(Receiver::Name(owner)) => {
                        self.use_name(owner, e.at);
                        // A worker can contain a nested launch or a synchronous
                        // initializer. Both need the enclosing bindings.
                        if n == "Go" || n == "Do" || n == "Range" {
                            if let [Expr {
                                kind: Function(name),
                                ..
                            }] = args.as_slice()
                            {
                                if let Some(child) = self.literals.get(name) {
                                    self.function(child);
                                }
                            }
                        }
                    }
                    Some(Receiver::Result(inner)) => self.expr(inner),
                    Some(Receiver::Member(path)) => self.use_name(&path.0, e.at),
                }
                self.exprs(args);
            }
            Record(_, fields) => {
                for (_, _, v) in fields {
                    self.expr(v)
                }
            }
            MakeChannel(_, Some(size)) => self.expr(size),
            Nil
            | Int(_)
            | Large(_)
            | Real(_)
            | Bool(_)
            | Text(_)
            | Function(_)
            | Instance(..)
            | MakeMap(_)
            | Signal
            | MakeChannel(_, None) => (),
        }
    }
    fn exprs(&mut self, exprs: &[Expr]) {
        for e in exprs {
            self.expr(e)
        }
    }
    fn block(&mut self, body: &[Stmt]) {
        let mark = self.bound.len();
        for s in body {
            self.statement(s);
        }
        self.bound.truncate(mark);
    }
    fn statement(&mut self, s: &Stmt) {
        use Statement::*;
        let mark = self.bound.len();
        match &s.kind {
            Let(n, e) => {
                self.expr(e);
                self.bound.push(n.clone());
                return;
            }
            Var(n, _, init) => {
                if let Some(e) = init {
                    self.expr(e)
                }
                self.bound.push(n.clone());
                return;
            }
            Unpack(names, e) => {
                self.expr(e);
                self.bound.extend(names.iter().cloned());
                return;
            }
            Assign(p, e) | Update(p, _, e) => {
                self.path(p, s.at);
                self.expr(e);
            }
            Multi(paths, values) => {
                for p in paths {
                    self.path(p, s.at)
                }
                self.exprs(values);
            }
            Eval(e) | Defer(e, _) | Go(e) => self.expr(e),
            Return(es) => self.exprs(es),
            Send(ch, _, v) => {
                self.expr(ch);
                self.expr(v);
            }
            If(init, test, yes, no) => {
                if let Some(i) = init {
                    self.statement(i)
                }
                self.expr(test);
                self.block(yes);
                self.block(no);
            }
            Switch(init, tag, cases) => {
                if let Some(i) = init {
                    self.statement(i)
                }
                if let Some(t) = tag {
                    self.expr(t)
                }
                for c in cases {
                    self.exprs(&c.matches);
                    self.block(&c.body);
                }
            }
            Select(cases) => {
                for c in cases {
                    if let Some(comm) = &c.comm {
                        self.statement(comm)
                    }
                    self.block(&c.body);
                    self.bound.truncate(mark);
                }
            }
            For(init, test, step, body) => {
                if let Some(i) = init {
                    self.statement(i)
                }
                if let Some(t) = test {
                    self.expr(t)
                }
                if let Some(i) = step {
                    self.statement(i)
                }
                self.block(body);
            }
            Range(names, e, body) => {
                self.expr(e);
                self.bound.extend(names.iter().map(|(_, n)| n.clone()));
                self.block(body);
            }
            Unsafe(body) => self.block(body),
            Break | Continue => (),
        }
        self.bound.truncate(mark);
    }
}
