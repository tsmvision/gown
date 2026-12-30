//! A map lookup copies an int. No references into resizable storage escape.
use super::*;

impl Table {
    pub(super) fn map_signatures(&mut self) {
        let shared = (Mode::Shared, Ty::StringIntMap);
        let unique = (Mode::Unique, Ty::StringIntMap);
        let mut parameters = [None; crate::Callback::MAX_INPUTS];
        parameters[..2].fill(Some(crate::CallbackScalar::Integer(Integer::Int)));
        let predicate = Ty::Callback(crate::Callback {
            parameters,
            output: Some(crate::CallbackScalar::Bool),
        });
        for (name, args, ret) in [
            ("Clone", vec![shared], vec![Ty::StringIntMap]),
            ("Copy", vec![unique, shared], vec![]),
            ("Equal", vec![shared, shared], vec![Ty::Bool]),
            (
                "EqualFunc",
                vec![shared, shared, (Mode::Value, predicate)],
                vec![Ty::Bool],
            ),
        ] {
            self.functions
                .insert(format!("maps.{name}"), Signature { args, ret });
        }
    }
}

impl Builder<'_> {
    fn map_write(&self, slot: Slot, at: Span) -> Result<()> {
        let local = &self.out.locals[slot];
        if local.mode == Mode::Shared {
            return Err(at
                .error("E202", self.shared_write_message(slot))
                .note(local.at, "the map is borrowed for reading here"));
        }
        Ok(())
    }

    pub(super) fn map_entry(
        &self,
        path: &Path,
        at: Span,
        write: bool,
    ) -> Result<Option<(Slot, String)>> {
        let Part::Index(key) = &path.part else { return Ok(None) };
        let s = self.slot(&path.name, at)?;
        if self.out.locals[s].ty != Ty::StringIntMap {
            return Ok(None);
        }
        if write {
            self.map_write(s, at)?;
        }
        let Value::Text(text) = &key.kind else {
            return Err(key.at.error("E102", "map[string]int requires a string literal key"));
        };
        Ok(Some((s, text.clone())))
    }

    pub(super) fn map_lookup(&mut self, s: Slot, key: String, ok: Option<Temp>, at: Span) -> Temp {
        let result = self.temp();
        self.emit(at, Action::MapLookup(result, ok, s, key));
        result
    }

    pub(super) fn comma_ok(&mut self, expr: Expr) -> Result<Vec<(Temp, Ty)>> {
        let error = || {
            expr.at
                .error("E102", "two-name declaration requires a map lookup")
        };
        let Value::Read(path) = expr.kind else { return Err(error()) };
        let (s, key) = self.map_entry(&path, expr.at, false)?.ok_or_else(error)?;
        let ok = self.temp();
        let value = self.map_lookup(s, key, Some(ok), expr.at);
        Ok(vec![(value, Ty::Int), (ok, Ty::Bool)])
    }

    pub(super) fn delete(&mut self, args: &[Expr], at: Span) -> Result<()> {
        let [Expr { kind: Value::Read(Path { name, part: Part::Whole }), .. }, key] = args else {
            return Err(at.error("E102","delete needs a map name and a string literal key"));
        };
        let s = self.slot(name, at)?;
        if self.out.locals[s].ty != Ty::StringIntMap {
            return Err(at.error("E102", "delete requires a map[string]int"));
        }
        self.map_write(s, at)?;
        let Value::Text(text) = &key.kind else {
            return Err(key.at.error("E102","delete requires a string literal key"));
        };
        self.emit(at, Action::MapSet(s, text.clone(), None));
        Ok(())
    }
}
