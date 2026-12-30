//! Record cleanup methods, file reservations and checked reader borrows.
use super::*;

impl Table {
    // Resolve the method only after the complete signature pass. A shared
    // receiver keeps the owner intact for the subsequent field releases.
    pub(super) fn register_cleanups(&mut self, records: &[frontend::Record]) -> Result<()> {
        for record in records {
            let Some((method, at)) = &record.cleanup else { continue };
            let ty = self.types[&record.name];
            let symbol = self.method(ty, method, *at)?;
            let expected = format!(
                "declare func (r &{}) {method}() with no result or one error result",
                record.name
            );
            let Some(sig) = self.functions.get(&symbol) else {
                return Err(at.error("E206", format!("missing cleanup method '{}.{method}'", record.name))
                    .help(expected));
            };
            if sig.args != [(Mode::Shared, ty)] || !matches!(sig.ret.as_slice(), [] | [Ty::Error]) {
                return Err(at
                    .error(
                        "E206",
                        "cleanup requires a shared receiver, no arguments and at most one error result",
                    )
                    .help(expected));
            }
            self.cleanup_methods.insert(symbol, *at);
        }
        Ok(())
    }

    pub(super) fn callable_method(&self, ty: Ty, name: &str, at: Span) -> Result<String> {
        let symbol = self.method(ty, name, at)?;
        if let Some(&decl) = self.cleanup_methods.get(&symbol) {
            if self.functions[&symbol].ret == [Ty::Error] {
                return Ok(symbol);
            }
            let mut error = at.error(
                "E206",
                format!("'{name}' runs automatically and cannot be called or deferred explicitly"),
            );
            if matches!(ty.record_id(), Some(id) if id >= self.record_base) {
                error = error.note(decl, "cleanup method designated here");
            }
            return Err(error.help(
                "let the owner leave scope or define a separate operation for explicit use",
            ));
        }
        Ok(symbol)
    }

    pub(super) fn scanner_signatures(&mut self) {
        self.functions.insert(
            "bufio.NewScanner".into(),
            Signature {
                args: vec![(Mode::Unique, Ty::Reader)],
                ret: vec![Ty::Scanner],
            },
        );
        for (name, mode, result) in [
            ("Scan", Mode::Unique, Ty::Bool),
            ("Text", Mode::Shared, Ty::String),
            (
                "Bytes",
                Mode::Shared,
                Ty::View(ViewKind::Buffer(Element::Byte)),
            ),
            ("Err", Mode::Shared, Ty::Error),
        ] {
            self.functions.insert(
                format!("bufio.Scanner.{name}"),
                Signature {
                    args: vec![(mode, Ty::Scanner)],
                    ret: vec![result],
                },
            );
        }
    }

    pub(super) fn io_signatures(&mut self) {
        self.functions
            .insert("io.Reader.Read".into(), read_signature(Ty::Reader));
    }

    pub(super) fn file_signatures(&mut self) {
        self.types.insert("os.File".into(), Ty::File);
        self.functions.insert(
            "os.Open".into(),
            Signature {
                args: vec![(Mode::Shared, Ty::String)],
                ret: vec![Ty::File, Ty::Error],
            },
        );
        self.functions
            .insert("os.File.Read".into(), read_signature(Ty::File));
        self.functions.insert(
            "os.File.Close".into(),
            Signature {
                args: vec![(Mode::Value, Ty::File)],
                ret: vec![Ty::Error],
            },
        );
    }
}

fn read_signature(ty: Ty) -> Signature {
    Signature {
        args: vec![
            (Mode::Unique, ty),
            (Mode::Unique, Ty::Buffer(Element::Byte)),
        ],
        ret: vec![Ty::INT, Ty::Error],
    }
}

impl Builder<'_> {
    pub(super) fn available(&self, s: Slot, at: Span) -> Result<()> {
        if let Some((_, first)) = self.deferred.iter().find(|(op, _)| op.reserves(s)) {
            let name = &self.out.locals[s].name;
            return Err(at.error("E206", format!("'{name}' is reserved for a deferred close"))
                .note(*first, "cleanup registered here")
                .help("keep this owner in place until return or transfer it without scheduling cleanup"));
        }
        Ok(())
    }

    pub(super) fn reserve(&mut self, expr: Expr, at: Span) -> Result<()> {
        let unsupported = || {
            at.error(
                "E206",
                "defer requires an owned file Close() or a designated cleanup method returning error",
            )
        };
        let Value::Call(Some(Receiver::Name(owner)), name, args) = expr.kind else {return Err(unsupported())};
        let slot = self.slot(&owner, at)?;
        let local = &self.out.locals[slot];
        let designated = if local.ty.record_id().is_some() {
            let symbol = self.table.callable_method(local.ty, &name, at)?;
            self.table.cleanup_methods.contains_key(&symbol)
        } else {
            local.ty == Ty::File && name == "Close"
        };
        if !designated || !args.is_empty() || local.mode != Mode::Value {
            return Err(unsupported());
        }
        self.available(slot, at)?;
        self.emit(at, Action::ReserveClose(slot));
        self.deferred.push((Deferred::Release(slot), at));
        Ok(())
    }

    // The adapter never escapes its input lifetime. Its Read method must accept
    // two exclusive borrows and return the count and the error together.
    pub(super) fn reader(&mut self, source: Place, at: Span) -> Result<Place> {
        let ty = self.out.ty(source);
        if ty == Ty::Reader {
            return Ok(source);
        }
        let expected = read_signature(ty);
        let mismatch = || {
            at.error(
                "E102",
                "io.Reader requires Read(p &mut []byte) (int, error) on an exclusive receiver",
            )
        };
        let method = self.table.method(ty, "Read", at).map_err(|_| mismatch())?;
        let sig = self.table.functions.get(&method).ok_or_else(mismatch)?;
        if sig.args != expected.args || sig.ret != expected.ret {
            return Err(mismatch());
        }
        let s = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty: Ty::Reader,
            mode: Mode::Unique,
        });
        self.emit(at, Action::Reader(s, source, method));
        Ok(Place::local(s))
    }
}
