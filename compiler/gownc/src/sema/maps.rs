//! A map lookup copies an int. No references into resizable storage escape.
use super::*;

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

    pub(super) fn map_lookup(
        &mut self,
        s: Slot,
        key: String,
        ok: Option<Temp>,
        at: Span,
    ) -> Operand {
        let result = self.temp();
        self.emit(at, Action::MapLookup(result, ok, s, key));
        Operand::Temp(result)
    }

    pub(super) fn comma_ok(
        &mut self,
        name: String,
        found: String,
        expr: Expr,
        at: Span,
    ) -> Result<()> {
        let error = || {
            expr.at
                .error("E102", "two-name declaration requires a map lookup")
        };
        let Value::Read(path) = expr.kind else { return Err(error()) };
        let (s, key) = self.map_entry(&path, expr.at, false)?.ok_or_else(error)?;
        let ok = (found != "_").then(|| self.temp());
        let result = self.map_lookup(s, key, ok, expr.at);
        if name != "_" {
            let dst = self.declare(name, Ty::Int, Mode::Value, at)?;
            self.emit(at, Action::Store(Place::local(dst), result));
        }
        if let Some(ok) = ok {
            let flag = self.declare(found, Ty::Bool, Mode::Value, at)?;
            self.emit(at, Action::Store(Place::local(flag), Operand::Temp(ok)));
        }
        Ok(())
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
