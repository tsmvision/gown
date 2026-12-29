//! File cleanup reservations and checked adaptation of exclusive reader borrows.
use super::*;

impl Table {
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
            ("Bytes", Mode::Shared, Ty::View(Element::Byte)),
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
        ret: vec![Ty::Int, Ty::Error],
    }
}

impl Builder<'_> {
    pub(super) fn available(&self, s: Slot, at: Span) -> Result<()> {
        if let Some((_, first)) = self.deferred.iter().find(|(slot, _)| *slot == s) {
            let name = &self.out.locals[s].name;
            return Err(at.error("E206", format!("'{name}' is reserved for a deferred close"))
                .note(*first, "cleanup registered here")
                .help("keep this file in place until return or transfer it without scheduling a close"));
        }
        Ok(())
    }

    pub(super) fn reserve(&mut self, expr: Expr, at: Span) -> Result<()> {
        let unsupported = || {
            at.error(
                "E206",
                "defer requires an owned os.File and a direct Close() call",
            )
        };
        let Value::Call(Some(Receiver::Name(owner)), name, args) = expr.kind else {return Err(unsupported())};
        let slot = self.slot(&owner, at)?;
        let local = &self.out.locals[slot];
        if name != "Close" || !args.is_empty() || local.ty != Ty::File || local.mode != Mode::Value
        {
            return Err(unsupported());
        }
        self.available(slot, at)?;
        self.emit(at, Action::ReserveClose(slot));
        self.deferred.push((slot, at));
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
