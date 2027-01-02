// Copyright 2013 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapt missingMethod in Go 1.27.5 src/cmd/compile/internal/types2/lookup.go.
// See ../llvm/scheduler/LICENSE and PATENTS.
use super::*;

pub(super) const LOCKER: Ty = Ty::Interface(resources::IO_INTERFACES.len());

pub(super) struct Spec {
    pub(super) name: String,
    methods: Vec<String>,
}

fn key(id: usize, index: usize) -> String {
    format!("method.interface.{id}.{index}")
}

pub(super) fn view(ret: Vec<Ty>, at: Span) -> Result<Vec<Ty>> {
    let kind = match ret.as_slice() {
        [Ty::Buffer(element)] => ViewKind::Buffer(*element),
        [Ty::String] => ViewKind::Text,
        _ => {
            return Err(at.error(
                "E205",
                "only shared buffer and string views may be returned",
            ))
        }
    };
    Ok(vec![Ty::View(kind)])
}

impl Table {
    pub(super) fn register_interfaces(&mut self, decls: Vec<frontend::Interface>) -> Result<()> {
        // Fixed IDs also work for signatures arriving from another package
        // when the caller has no direct import of io.
        if self.interfaces.is_empty() {
            for &(name, methods) in resources::IO_INTERFACES {
                let id = self.interfaces.len();
                debug_assert!(methods.windows(2).all(|p| p[0] < p[1]));
                for (index, method) in methods.iter().enumerate() {
                    self.functions.insert(
                        key(id, index),
                        resources::io_method(Ty::Interface(id), method),
                    );
                }
                self.interfaces.push(Spec {
                    name: name.into(),
                    methods: methods.iter().map(|&m| m.into()).collect(),
                });
            }
            let methods = ["Lock", "Unlock"];
            let id = self.interfaces.len();
            debug_assert_eq!(Ty::Interface(id), LOCKER);
            for (index, _) in methods.iter().enumerate() {
                self.functions.insert(
                    key(id, index),
                    Signature {
                        args: vec![(Mode::Unique, LOCKER)],
                        ret: vec![],
                    },
                );
            }
            self.interfaces.push(Spec {
                name: "sync.Locker".into(),
                methods: methods.iter().map(|&m| m.into()).collect(),
            });
        }
        self.interface_base = self.interfaces.len();
        // Register all names before resolving any method parameter.
        for d in &decls {
            let ty = Ty::Interface(self.interfaces.len());
            if self.packages.contains_key(&d.name)
                || builtin(&d.name)
                || d.name == "main"
                || self.constants.contains_key(&d.name)
                || self.types.insert(d.name.clone(), ty).is_some()
            {
                return Err(d.at.error("E101", "duplicate or reserved type name"));
            }
            self.interfaces.push(Spec {
                name: d.name.clone(),
                methods: d.methods.iter().map(|m| m.name.clone()).collect(),
            });
        }
        for (id, d) in (self.interface_base..).zip(decls) {
            for (index, m) in d.methods.into_iter().enumerate() {
                let sig = m.signature;
                let mut args = vec![(m.mode, Ty::Interface(id))];
                let mut names = HashMap::new();
                for (pos, n) in sig
                    .args
                    .iter()
                    .map(|p| (p.at, &p.name))
                    .chain(sig.result_names.iter().map(|(p, n)| (*p, n)))
                {
                    if n != "_" {
                        if let Some(first) = names.insert(n, pos) {
                            return Err(pos
                                .error("E101", format!("duplicate method parameter '{n}'"))
                                .note(first, "first declared here"));
                        }
                    }
                }
                for p in &sig.args {
                    args.push(self.parameter(p)?);
                }
                let mut ret = sig
                    .ret
                    .iter()
                    .map(|r| self.resolve(r, m.at))
                    .collect::<Result<Vec<_>>>()?;
                if sig.borrowed {
                    if let Some(input) = sig.args.iter().find(|p| p.mode != Mode::Value) {
                        return Err(m
                            .at
                            .error(
                                "E205",
                                "a borrowed interface result must come from the receiver alone",
                            )
                            .note(
                                input.at,
                                format!("'{}' would be a second borrowed input", input.name),
                            )
                            .help("return an owner or remove other borrowed inputs"));
                    }
                    ret = view(ret, m.at)?;
                }
                self.functions
                    .insert(key(id, index), Signature { args, ret });
            }
        }
        Ok(())
    }

    pub(super) fn interface_method(&self, id: usize, name: &str, at: Span) -> Result<String> {
        let spec = &self.interfaces[id];
        if id < self.interface_base && !sources::public(name) {
            return Err(at.error("E101", format!("method '{name}' is private to its package")));
        }
        spec.methods
            .binary_search_by(|m| m.as_str().cmp(name))
            .map(|i| key(id, i))
            .map_err(|_| {
                at.error(
                    "E101",
                    format!("interface '{}' has no method '{name}'", spec.name),
                )
            })
    }
}

impl Builder<'_> {
    // Start with the required method set. Stop at the first absent method,
    // field or incompatible signature. Include the two borrow modes in
    // equivalence and allow a larger borrowed interface to supply a subset.
    pub(super) fn interface(
        &mut self,
        source: Place,
        id: usize,
        mode: Mode,
        at: Span,
    ) -> Result<Place> {
        let ty = self.out.ty(source);
        let target = Ty::Interface(id);
        if ty == target {
            return Ok(source);
        }
        if self.table.testing_tb == Some(target) && self.table.testing != Some(ty) {
            return Err(at.error("E102", "testing.TB requires a borrowed testing.T"));
        }
        let spec = &self.table.interfaces[id];
        // Other bundled handles may have a private runtime ABI or a special
        // cleanup protocol. Require matching signatures for each supported type.
        if ty.record_id().is_none()
            && !matches!(
                ty,
                Ty::Interface(_)
                    | Ty::Timer
                    | Ty::Mutex
                    | Ty::RwMutex
                    | Ty::ReadLocker
                    | Ty::CondLocker
                    | Ty::Ticker
                    | Ty::Instant
                    | Ty::Location
                    | Ty::File
                    | Ty::Conn
                    | Ty::Listener
                    | Ty::ByteBuffer
                    | Ty::DiscardWriter
                    | Ty::HexDumper
                    | Ty::CodecWriter(_)
                    | Ty::CodecReader(_)
                    | Ty::StreamReader
                    | Ty::NopReader(_)
                    | Ty::MultiReader
                    | Ty::MultiWriter
                    | Ty::SectionReader
                    | Ty::OffsetWriter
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
                    | Ty::BytesReader
                    | Ty::StringReader
            )
        {
            return Err(at
                .error(
                    "E102",
                    format!(
                        "'{}' cannot supply the methods of '{}'",
                        self.type_name(ty),
                        spec.name
                    ),
                )
                .help("use a record with matching borrowed receiver methods"));
        }
        let mut methods = Vec::with_capacity(spec.methods.len());
        for (index, name) in spec.methods.iter().enumerate() {
            let required = &self.table.functions[&key(id, index)];
            let reason = |detail: &str| {
                at.error(
                    "E102",
                    format!(
                        "'{}' does not implement '{}': {detail} '{name}'",
                        self.type_name(ty),
                        spec.name
                    ),
                )
            };
            if id < self.table.interface_base && !sources::public(name) {
                return Err(reason("private method"));
            }
            let symbol = self
                .table
                .method(ty, name, at)
                .map_err(|_| reason("missing or inaccessible method"))?;
            let Some(found)=self.table.functions.get(&symbol) else{
                return Err(reason(if self.table.field(ty,name,at).is_ok(){"field instead of method"}else{"missing method"}));
            };
            if self.table.cleanup_methods.contains_key(&symbol) {
                return Err(at.error(
                    "E206",
                    format!("cleanup method '{name}' requires its owner"),
                ));
            }
            if found.args.first() != Some(&(required.args[0].0, ty))
                || found.args[1..] != required.args[1..]
                || found.ret != required.ret
            {
                let mut error =
                    if matches!(ty, Ty::Interface(_)) && found.args[0].0 != required.args[0].0 {
                        reason("projection changes receiver permission for method")
                    } else {
                        reason("wrong signature for method")
                    };
                if let Some(pos) = self.table.function_sites.get(&symbol) {
                    error = error.note(*pos, "implementation declared here");
                }
                let describe = |sig: &Signature| {
                    let params = sig
                        .args
                        .iter()
                        .map(|(mode, t)| {
                            format!(
                                "{}{}",
                                match mode {
                                    Mode::Shared => "&",
                                    Mode::Unique => "&mut ",
                                    Mode::Value => "",
                                },
                                self.type_name(*t)
                            )
                        })
                        .collect::<Vec<_>>();
                    let results = sig
                        .ret
                        .iter()
                        .map(|t| self.type_name(*t))
                        .collect::<Vec<_>>();
                    format!(
                        "({}) {name}({}) ({})",
                        params[0],
                        params[1..].join(", "),
                        results.join(", ")
                    )
                };
                let mut want = required.clone();
                want.args[0].1 = ty;
                return Err(error.help(format!(
                    "need {}, found {}",
                    describe(&want),
                    describe(found)
                )));
            }
            methods.push(if let Ty::Interface(other) = ty {
                let pos = self.table.interfaces[other]
                    .methods
                    .binary_search(name)
                    .unwrap();
                MethodRef::Project(pos)
            } else {
                MethodRef::Direct(symbol)
            });
        }
        let slot = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: target,
            mode,
        });
        self.emit(at, Action::Interface(slot, source, methods));
        Ok(Place::local(slot))
    }
}
