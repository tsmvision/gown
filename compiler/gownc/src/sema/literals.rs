// Copyright 2024 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../llvm/scheduler/LICENSE. See also ../llvm/scheduler/PATENTS.
//
// Adapted from Go 1.27.5 src/cmd/compile/internal/types2/literals.go.
// A promoted key names a path of storage indices. Reserve that path
// before lowering values, including the prefixes shared by sibling keys.
use super::*;

impl Table {
    fn initializer_path(&self, ty: Ty, key: &str, at: Span) -> Result<Vec<usize>> {
        let mut level = vec![(ty, vec![])];
        while !level.is_empty() {
            let mut found = None;
            let mut deeper = Vec::new();
            for (record, path) in level {
                let id = record.record_id().unwrap();
                if self.fields[id].contains_key(key) {
                    let index = self.field(record, key, at)?;
                    if found.is_some() {
                        return Err(at
                            .error("E101", format!("ambiguous promoted field '{key}'"))
                            .help("initialize each embedded record with its own literal"));
                    }
                    let mut result = path;
                    result.push(index);
                    found = Some(result);
                    continue;
                }
                let info = &self.record_fields[id];
                for &(index, public) in &info.embedded {
                    if id < self.record_base && !public {
                        continue;
                    }
                    let mut prefix = path.clone();
                    prefix.push(index);
                    deeper.push((info.member(record, index), prefix));
                }
            }
            if let Some(path) = found {
                return Ok(path);
            }
            level = deeper;
        }
        Err(at.error("E101", format!("unknown field '{key}'")))
    }
}

impl Builder<'_> {
    // A temporary has no source name. Each execution initializes it afresh.
    pub(super) fn begin_literal(&mut self, ty: Ty, at: Span) -> Slot {
        let slot = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty,
            mode: Mode::Value,
        });
        self.emit(at, Action::Zero(slot));
        slot
    }

    pub(super) fn finish_literal(&mut self, slot: Slot, at: Span) -> Operand {
        if self.out.locals[slot].ty.needs_release() {
            let t = self.temp();
            self.emit(at, Action::Move(t, slot));
            Operand::Temp(t)
        } else {
            self.load(Place::local(slot), at)
        }
    }

    pub(super) fn record_literal(
        &mut self,
        ty: Ty,
        items: Vec<(String, Span, Expr)>,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        let root = self.begin_literal(ty, at);
        let mut used = HashMap::<(Slot, usize), (Option<Slot>, Span)>::new();
        let mut children = vec![];
        let mut stores = vec![];
        for (key, pos, value) in items {
            let path = self.table.initializer_path(ty, &key, pos)?;
            let mut slot = root;
            for (i, &index) in path.iter().enumerate() {
                let last = i + 1 == path.len();
                let place = Place::element(slot, Operand::Literal(index as i64));
                if let Some(&(child, first)) = used.get(&(slot, index)) {
                    if let (false, Some(next)) = (last, child) {
                        slot = next;
                        continue;
                    }
                    let reason = if last && child.is_none() {
                        "duplicate initializer"
                    } else {
                        "cannot initialize both an embedded record and one of its fields"
                    };
                    return Err(pos
                        .error("E101", format!("{reason} for '{key}'"))
                        .note(first, "first initializer for this storage")
                        .help("initialize each field exactly once"));
                }
                if last {
                    used.insert((slot, index), (None, pos));
                    stores.push((place, pos, value));
                    break;
                }
                let child = self.begin_literal(self.out.ty(place), pos);
                used.insert((slot, index), (Some(child), pos));
                children.push((place, child, pos));
                slot = child;
            }
        }
        // Evaluate in lexical order even when keys interleave different
        // subtrees. Move each completed child into its parent exactly once.
        for (place, pos, value) in stores {
            let result = self.expected(value, self.out.ty(place))?;
            self.emit(pos, Action::Store(place, result));
        }
        for (place, child, pos) in children.into_iter().rev() {
            let result = self.finish_literal(child, pos);
            self.emit(pos, Action::Store(place, result));
        }
        Ok((self.finish_literal(root, at), ty))
    }
}
