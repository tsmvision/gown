//! String insertions transfer ownership. Queries and range lend the map.
use super::*;
use crate::maps::{Key, Map};

fn integer_predicate() -> Ty {
    let mut parameters = [None; crate::Callback::MAX_INPUTS];
    parameters[..2].fill(Some(crate::Scalar::Integer(Integer::Int)));
    Ty::Callback(crate::Callback::Scalar {
        parameters,
        output: Some(crate::Scalar::Bool),
    })
}

impl Table {
    pub(super) fn map_signatures(&mut self) {
        let shared = (Mode::Shared, Ty::COUNTS);
        let unique = (Mode::Unique, Ty::COUNTS);
        for (name, args, ret) in [
            ("Clone", vec![shared], vec![Ty::COUNTS]),
            ("Copy", vec![unique, shared], vec![]),
            ("Equal", vec![shared, shared], vec![Ty::Bool]),
            (
                "EqualFunc",
                vec![shared, shared, (Mode::Value, integer_predicate())],
                vec![Ty::Bool],
            ),
        ] {
            self.functions
                .insert(format!("maps.{name}"), Signature { args, ret });
        }
    }
}

impl Builder<'_> {
    // The grouped map representation stores every scalar key in a tagged
    // descriptor. The copy and comparison loops share the integer value layout.
    pub(super) fn map_signature(&self, mut sig: Signature, args: &[Expr]) -> Signature {
        let Some(ty) = args.first().and_then(|arg| self.argument_type(arg)) else { return sig };
        if matches!(ty, Ty::Map(m) if m.item.ty() == Ty::INT && m.key.ty() == Ty::INT) {
            for param in sig.args.iter_mut().map(|(_, ty)| ty).chain(&mut sig.ret) {
                if *param == Ty::COUNTS {
                    *param = ty;
                }
            }
        }
        sig
    }

    // Go 1.27.5 maps/iter.go. An immediately consumed All sequence can
    // use the same ownership and key duplication rules as Clone or Copy.
    pub(super) fn all_entries(&self, args: &mut [Expr], name: &str, at: Span) -> Result<()> {
        let count = if name == "Collect" { 1 } else { 2 };
        let err = || {
            at.error(
                "E102",
                format!("maps.{name} expects a maps.All(source) sequence"),
            )
            .help("use maps.Collect(maps.All(src)) or maps.Insert(&mut dst, maps.All(src))")
        };
        if args.len() != count {
            return Err(err());
        }
        let last = &mut args[count - 1];
        let Value::Call(Some(Receiver::Name(alias)), op, inputs) = &mut last.kind else {
            return Err(err());
        };
        if self.table.package(alias) != Some("maps") || op != "All" || inputs.len() != 1 {
            return Err(err());
        }
        *last = inputs.pop().unwrap();
        Ok(())
    }

    pub(super) fn delete_matching(
        &mut self,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "maps.DeleteFunc requires a synchronous call"));
        }
        let [input, predicate]: [Expr; 2] = args.try_into().map_err(|_| {
            at.error(
                "E102",
                "maps.DeleteFunc expects a writable map and a predicate",
            )
        })?;
        let (map, ty) = self.borrow_argument(input, Mode::Unique, None, false)?;
        let (name, callback) = match ty {
            Ty::COUNTS => {
                if let Value::Read(Path {
                    name,
                    part: Part::Whole,
                }) = &predicate.kind
                {
                    if self.vars.contains_key(name) {
                        return Err(predicate.at.error(
                            "E102",
                            "expected a function taking a borrowed key and an integer",
                        ));
                    }
                }
                let sig = Signature {
                    args: vec![(Mode::Shared, Ty::String), (Mode::Value, Ty::INT)],
                    ret: vec![Ty::Bool],
                };
                (
                    "maps.DeleteFunc",
                    self.static_callback(
                        predicate,
                        sig,
                        "func(key &string, value int) bool",
                        None,
                    )?,
                )
            }
            Ty::Map(m) if m.key.ty() == Ty::INT && m.item.ty() == Ty::INT => (
                "maps.DeleteFuncInt",
                self.callback_argument(predicate, integer_predicate())?,
            ),
            _ => {
                return Err(at.error(
                    "E102",
                    "maps.DeleteFunc expects map[string]int or map[int]int",
                ))
            }
        };
        self.emit(at, Action::Call(vec![], name.into(), vec![map, callback]));
        Ok(CallResult::Void)
    }

    fn map_write(&self, slot: Slot, at: Span) -> Result<()> {
        let local = &self.out.locals[slot];
        if local.mode == Mode::Shared {
            return Err(at
                .error("E202", self.shared_write_message(slot))
                .note(local.at, "the map is borrowed for reading here"));
        }
        Ok(())
    }

    pub(super) fn map_path<'a>(
        &self,
        path: &'a Path,
        at: Span,
        write: bool,
    ) -> Result<Option<(Slot, Map, &'a Expr)>> {
        let Part::Index(key)=&path.part else{return Ok(None)};
        let slot = self.slot(&path.name, at)?;
        let Ty::Map(ty)=self.out.locals[slot].ty else{return Ok(None)};
        if write {
            self.map_write(slot, at)?;
        }
        Ok(Some((slot, ty, key)))
    }

    pub(super) fn map_key(&mut self, e: &Expr, ty: Map, write: bool) -> Result<MapKey> {
        if ty.key != Key::Text {
            return self.expected(e.clone(), ty.key.ty()).map(MapKey::Scalar);
        }
        if let Some(text) = self.table.text(e) {
            return Ok(MapKey::Literal(text.into()));
        }
        if write {
            return self.expected(e.clone(), Ty::String).map(MapKey::Transfer);
        }
        self.string_place(e).map(MapKey::Read).ok_or_else(|| {
            e.at.error("E102", "expected a string literal or a named string key")
                .help("bind a computed string to a local before lookup")
        })
    }

    pub(super) fn map_lookup(&mut self, s: Slot, key: MapKey, ok: Option<Temp>, at: Span) -> Temp {
        let t = self.temp();
        self.emit(at, Action::MapLookup(t, ok, s, key));
        t
    }

    pub(super) fn bind_entry(
        &mut self,
        name: String,
        s: Slot,
        t: Temp,
        ty: Ty,
        at: Span,
    ) -> Result<()> {
        let dst = self.declare(name, ty, Mode::Shared, at)?;
        self.emit(at, Action::MapBind(dst, Place::local(s), t));
        Ok(())
    }

    pub(super) fn comma_ok(
        &mut self,
        expr: Expr,
        loan: &mut Option<(Slot, Temp)>,
    ) -> Result<Vec<(Temp, Ty)>> {
        let error = || {
            expr.at
                .error("E102", "two-name declaration requires a map lookup")
        };
        let Value::Read(path)=expr.kind else{return Err(error())};
        let (s, ty, key) = self.map_path(&path, expr.at, false)?.ok_or_else(error)?;
        let key = self.map_key(key, ty, false)?;
        let ok = self.temp();
        let value = self.map_lookup(s, key, Some(ok), expr.at);
        if ty.item.ty().needs_release() {
            *loan = Some((s, value));
        }
        Ok(vec![(value, ty.item.ty()), (ok, Ty::Bool)])
    }

    pub(super) fn delete(&mut self, args: &[Expr], at: Span) -> Result<()> {
        let [Expr{kind:Value::Read(Path{name,part:Part::Whole}),..},key]=args else{return Err(at.error("E102","delete needs a map name and a key"));};
        let s = self.slot(name, at)?;
        let Ty::Map(ty)=self.out.locals[s].ty else{return Err(at.error("E102","delete requires a map"));};
        self.map_write(s, at)?;
        let key = self.map_key(key, ty, false)?;
        self.emit(at, Action::MapSet(s, key, None));
        Ok(())
    }

    pub(super) fn take_entry(
        &mut self,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "maps.Take requires a direct call"));
        }
        let [Expr{kind:Value::Address(Path{name,part:Part::Whole},true),..},key]=args.as_slice() else{return Err(at.error("E203","maps.Take requires &mut owner and a key"));};
        let s = self.slot(name, at)?;
        let local = &self.out.locals[s];
        let Ty::Map(ty)=local.ty else{return Err(at.error("E102","maps.Take requires a map"));};
        if local.mode != Mode::Value {
            return Err(at.error("E203", "maps.Take requires &mut on the map owner"));
        }
        let key = self.map_key(key, ty, false)?;
        let (t, ok) = (self.temp(), self.temp());
        self.emit(at, Action::MapTake(t, ok, s, key));
        Ok(CallResult::Many(vec![(t, ty.item.ty()), (ok, Ty::Bool)]))
    }
}
