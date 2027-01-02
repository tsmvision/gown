// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../llvm/scheduler/LICENSE. See also ../llvm/scheduler/PATENTS.
//
// Adapted from Go 1.27.5 src/cmd/compile/internal/types2/call.go.
// Select the receiver once. Its permission and lifetime stay explicit
// in MIR even when the method is used as a synchronous callback.
use super::*;

pub(super) struct Bound {
    pub(super) selector: String,
    symbol: String,
}

// The receiver is addressable by the call checker, never by source code.
pub(super) fn binding(name: &str) -> String {
    format!("@method.{name}")
}

impl Builder<'_> {
    pub(super) fn bound_slot(&self, name: &str) -> Option<Slot> {
        if self.methods.is_empty() {
            return None;
        }
        self.vars.get(&binding(name)).copied()
    }

    pub(super) fn bind_method(&mut self, name: &str, expr: &Expr, at: Span) -> Result<bool> {
        let (path, argument) = match &expr.kind {
            Value::Read(path) => (path, None),
            Value::Instance(path, kind, _) => (path.as_ref(), Some(kind.as_str())),
            _ => return Ok(false),
        };
        let Part::Field(member) = &path.part else { return Ok(false) };
        let Some(&receiver) = self.vars.get(&path.name) else { return Ok(false) };
        let local = &self.out.locals[receiver];
        let ty = local.ty;
        match ty {
            Ty::Record(id, _) | Ty::OwnedRecord(id, _)
                if !self.table.fields[id].contains_key(member) => {}
            Ty::Interface(_) => {}
            _ => return Ok(false),
        }
        let base = self.table.callable_method(ty, member, expr.at)?;
        if self.table.cleanup_methods.contains_key(&base) {
            return Err(expr
                .at
                .error("E206", "a cleanup method must be called on its owner"));
        }
        let (symbol, selector) = match (self.table.generics.get(&base), argument) {
            (Some(generic), Some(arg)) => {
                let kind = self.forwarded_type(arg).unwrap_or(arg);
                if !generic.types.contains(&kind) {
                    return Err(expr.at.error(
                        "E102",
                        format!("'{kind}' violates the type constraint of '{member}'"),
                    ));
                }
                (format!("{base}.{kind}"), format!("{member}.{kind}"))
            }
            (Some(_), None) => {
                return Err(expr
                    .at
                    .error("E102", "a method value needs a concrete type argument")
                    .help(format!(
                        "instantiate '{member}' before binding the receiver"
                    )))
            }
            (None, Some(_)) => {
                return Err(expr
                    .at
                    .error("E102", format!("method '{member}' has no type parameter")))
            }
            (None, None) => (base, member.clone()),
        };
        let Some(sig) = self.table.functions.get(&symbol) else { return Ok(false) };
        let mode = sig.args[0].0;
        if mode == Mode::Unique && local.mode == Mode::Shared {
            return Err(expr
                .at
                .error("E203", self.shared_write_message(receiver))
                .note(local.at, "this receiver is read-only"));
        }
        let capture = if mode == Mode::Value {
            Some(self.expected(
                Expr {
                    at: expr.at,
                    kind: Value::Read(Path {
                        name: path.name.clone(),
                        part: Part::Whole,
                    }),
                },
                ty,
            )?)
        } else {
            self.check_borrow(Place::local(receiver), expr.at)?;
            None
        };
        let dst = self.declare(name.into(), ty, mode, at)?;
        self.vars.remove(name);
        self.vars.insert(binding(name), dst);
        self.methods.insert(dst, Bound { symbol, selector });
        let op = match capture {
            Some(value) => Action::Store(Place::local(dst), value),
            None => Action::Bind(dst, Place::local(receiver), None),
        };
        self.emit(at, op);
        Ok(true)
    }

    pub(super) fn method_callback(&self, slot: Slot, ty: Ty, at: Span) -> Result<Argument> {
        let local = &self.out.locals[slot];
        let Ty::Callback(callback) = ty else {
            return Err(at.error("E205", "this callback may retain the method receiver"));
        };
        if local.mode == Mode::Value {
            return Err(at
                .error("E205", "a callback requires a borrowed method receiver")
                .note(local.at, "the method captured its receiver by value"));
        }
        let found = &self.table.functions[&self.methods[&slot].symbol];
        let expected = Signature::from(callback);
        if found.args[1..] != expected.args || found.ret != expected.ret {
            return Err(at
                .error(
                    "E102",
                    format!("method value '{}' must match {callback}", local.name),
                )
                .note(local.at, "bound method declared here"));
        }
        Ok(Argument::Borrow(
            Place::local(slot),
            local.mode == Mode::Unique,
            at,
        ))
    }

    pub(super) fn method_adapter(
        &mut self,
        name: String,
        args: &[Argument],
        method: bool,
        site: &CallSite,
        at: Span,
    ) -> Result<String> {
        let mut bindings = Vec::new();
        for (i, arg) in args.iter().enumerate().skip(usize::from(method)) {
            let Argument::Borrow(place, _, pos) = arg else { continue };
            let Some(bound) = self.methods.get(&place.slot) else { continue };
            if !matches!(site, CallSite::Direct) {
                return Err(pos.error("E205", "a method callback requires a synchronous call"));
            }
            bindings.push((i, bound.symbol.clone()));
        }
        Ok(self.tasks.adapters.request(name, bindings, at))
    }
}

// Internal Gown callbacks have a visible body. Specialize the callback
// slot to a receiver borrow and replace Invoke with a normal method call.
// A foreign code pointer can never carry this implicit lifetime.
type Bindings = Vec<(usize, String)>;

#[derive(Default)]
pub(super) struct Adapters {
    requests: Vec<(String, Bindings, Span)>,
}

impl Adapters {
    fn request(&mut self, target: String, methods: Bindings, at: Span) -> String {
        if methods.is_empty() {
            return target;
        }
        let index = self
            .requests
            .iter()
            .position(|(name, bindings, _)| *name == target && *bindings == methods)
            .unwrap_or_else(|| {
                self.requests.push((target, methods, at));
                self.requests.len() - 1
            });
        format!("bound.{index}")
    }

    pub(super) fn lower(
        mut self,
        table: &Table,
        functions: &mut Vec<Function>,
        dependencies: &[Function],
        bundled: &[Function],
    ) -> Result<()> {
        if self.requests.is_empty() {
            return Ok(());
        }
        let bodies: HashMap<_, _> = functions
            .iter()
            .enumerate()
            .filter(|(_, f)| f.linkage == Linkage::Internal)
            .map(|(i, f)| (f.name.clone(), i))
            .collect();
        let mut index = 0;
        while index < self.requests.len() {
            let (target, methods, at) = self.requests[index].clone();
            // Borrowed methods can be forwarded through synchronous visitors and mappers.
            // Its qualified MIR is available here, including recursive calls.
            // Keep foreign pointers and unrelated dependencies out of this path.
            let body = bodies.get(&target).map(|&i| &functions[i]).or_else(|| {
                dependencies.iter().chain(bundled).find(|f| {
                    f.name == target
                        && f.standard.is_some()
                        && f.linkage == Linkage::Internal
                        && methods.iter().all(|&(i, _)| {
                            matches!(
                                f.locals[i].ty,
                                Ty::Callback(
                                    crate::Callback::WalkDir(..)
                                        | crate::Callback::TextMapper
                                        | crate::Callback::ByteMapper
                                )
                            )
                        })
                })
            });
            let Some(body) = body else {
                return Err(at.error("E205", "a bound callback requires a local Gown function body")
                    .help("call the method directly or use a local synchronous callback"));
            };
            let mut f = body.clone();
            f.name = format!("bound.{index}");
            // A compiler-assisted package such as os has a private record
            // table. The injected receiver is defined in the caller's graph.
            f.record_fields = table.record_fields.clone();
            for (slot, symbol) in &methods {
                let local = &mut f.locals[*slot];
                (local.mode, local.ty) = table.functions[symbol].args[0];
            }
            for inst in &mut f.code {
                match &mut inst.op {
                    Action::Invoke(result, slot, args) => {
                        let Some((_, method)) = methods.iter().find(|(i,_)| *i == *slot) else { continue };
                        let signature = &table.functions[method];
                        let mut values = vec![Argument::Borrow(
                            Place::local(*slot),
                            signature.args[0].0 == Mode::Unique,
                            inst.at,
                        )];
                        values.append(args);
                        inst.op =
                            Action::Call(result.iter().copied().collect(), method.clone(), values);
                    }
                    Action::Call(_, callee, args) => {
                        let mut forwarded = vec![];
                        for (i, arg) in args.iter_mut().enumerate() {
                            let Argument::Forward(slot, pos) = arg else { continue };
                            let Some((_, method)) = methods.iter().find(|(j,_)| *j == *slot) else { continue };
                            forwarded.push((i, method.clone()));
                            *arg = Argument::Borrow(
                                Place::local(*slot),
                                f.locals[*slot].mode == Mode::Unique,
                                *pos,
                            );
                        }
                        if !forwarded.is_empty() {
                            *callee = self.request(callee.clone(), forwarded, at);
                        }
                    }
                    _ => (),
                }
            }
            functions.push(f);
            index += 1;
        }
        Ok(())
    }
}
