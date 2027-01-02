// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../llvm/scheduler/LICENSE. See also ../llvm/scheduler/PATENTS.
//
//! Imported and exported signatures share the same restrictions. Only
//! explicitly laid out records can be borrowed across a foreign call.
use super::*;

impl Table {
    pub(super) fn register_c_layout(&mut self, id: usize, record: &frontend::Record) -> Result<()> {
        if record.fields.is_empty() {
            return Err(record
                .at
                .error("E301", "@repr(C) requires at least one field"));
        }
        // Adapted from calcStructOffset and CalcStructSize in Go 1.27.5
        // src/cmd/compile/internal/types/size.go. See ../llvm/scheduler/LICENSE.
        // Natural integer alignment is the same on the supported desktop ABIs.
        let round = |value: usize, alignment: usize| (value + alignment - 1) & !(alignment - 1);
        let mut layout = CLayout {
            members: vec![],
            offsets: vec![],
            size: 0,
            widest: Integer::Uint8,
            depth: 0,
        };
        for field in &record.fields {
            let (ty, size, widest) = match &field.kind {
                frontend::FieldKind::Integer(k) => (k.ty(), k.bits() as usize / 8, *k),
                frontend::FieldKind::Nested(name) => {
                    if name.contains('.') {
                        return Err(field
                            .at
                            .error("E301", "C layout requires a local @repr(C) record"));
                    }
                    let Some(&child @ Ty::Record(index, _)) = self.types.get(name) else {
                        return Err(field.at.error("E301", "C layout requires an earlier @repr(C) record")
                            .help("declare the nested native type first and avoid recursive storage"));
                    };
                    let Some(inner) = &self.record_fields[index].native else {
                        return Err(field.at.error("E301", "a nested private record has no C layout")
                            .help("use @repr(C) on the nested type"));
                    };
                    layout.depth = layout.depth.max(inner.depth + 1);
                    (child, inner.size, inner.widest)
                }
                _ => {
                    return Err(field
                        .at
                        .error("E301", "an owned field cannot cross the C layout boundary")
                        .help("use integer fields or an earlier @repr(C) record"))
                }
            };
            let offset = round(layout.size, widest.bits() as usize / 8);
            layout.members.push(ty);
            layout.offsets.push(offset);
            layout.size = offset + size;
            if widest.bits() > layout.widest.bits() {
                layout.widest = widest;
            }
            if layout.depth > 32 || layout.size > 8192 * 8 {
                return Err(field.at.error(
                    "E301",
                    "native record exceeds 32 levels or 8192 storage words",
                ));
            }
        }
        layout.size = round(layout.size, layout.widest.bits() as usize / 8);
        std::rc::Rc::make_mut(&mut self.record_fields)[id].native = Some(layout);

        self.c_records.insert(id);
        Ok(())
    }

    pub(super) fn check_c_signature(
        &self,
        f: &frontend::Function,
        args: &[(Mode, Ty)],
        ret: &[Ty],
    ) -> Result<()> {
        // Narrow parameters need target-specific extension attributes.
        if ret
            .iter()
            .chain(
                args.iter()
                    .filter_map(|(mode, t)| (*mode == Mode::Value).then_some(t)),
            )
            .any(|ty| matches!(ty,Ty::Number(k) if k.bits()<32))
        {
            return Err(f.at.error("E301", "C integer arguments and results narrower than 32 bits require a pointer or a wider wrapper"));
        }
        if ret.len() > 1 || ret.iter().any(|t| !t.is_integer() && *t != Ty::Bool) {
            return Err(f.at.error(
                "E301",
                "C functions return one integer, one bool or nothing",
            ));
        }
        for (param, &(mode, ty)) in f.args.iter().zip(args) {
            if matches!(ty, Ty::Callback(crate::Callback::ByteMapper)) {
                return Err(param
                    .at
                    .error("E301", "a byte mapper requires a synchronous Gown call"));
            }
            if matches!(ty, Ty::Callback(crate::Callback::TextMapper)) {
                return Err(param
                    .at
                    .error("E301", "a text mapper requires a synchronous Gown call"));
            }
            if matches!(ty, Ty::Callback(crate::Callback::WalkDir(..))) {
                return Err(param
                    .at
                    .error("E301", "fs.WalkDirFunc requires a synchronous Gown call"));
            }
            if matches!(ty, Ty::Callback(_)) {
                continue;
            }

            if ty == Ty::Bool && mode != Mode::Value {
                return Err(param
                    .at
                    .error("E301", "a C bool must be passed by value")
                    .help("pass bool by value or borrow a uint32 status word"));
            }
            if ty.is_integer() || ty == Ty::Bool {
                continue;
            }
            if let Ty::Array(n, _) = ty {
                if mode == Mode::Value {
                    return Err(param
                        .at
                        .error("E301", "C arrays must be passed by reference")
                        .help("use &[N]T or &mut [N]T with a matching C pointer to an array"));
                }
                if n == 0 {
                    return Err(param
                        .at
                        .error("E301", "a borrowed C array must have at least one element")
                        .help("use a positive array length in the foreign declaration"));
                }
                continue;
            }
            if let Ty::Record(id, _) = ty {
                if mode == Mode::Value {
                    return Err(param
                        .at
                        .error("E301", "C structs must be passed by reference")
                        .help("borrow the struct with & or &mut"));
                }
                if self.c_records.contains(&id) {
                    continue;
                }
                return Err(param
                    .at
                    .error("E301", "a private struct has no C layout guarantee")
                    .help("declare the struct with @repr(C) and use int, int64 or uint32 fields"));
            }
            return Err(param.at.error(
                "E301",
                "expected an integer, bool, integer borrow, borrowed fixed array, callback or borrowed @repr(C) struct",
            ));
        }
        Ok(())
    }
}

impl Builder<'_> {
    // Resolve to the exact original storage before borrow checking. A
    // projection into an array must stay within the same allocation.
    pub(super) fn raw_place(
        &self,
        slot: Slot,
        write: bool,
        offset: u64,
        at: Span,
    ) -> Result<Place> {
        let local = &self.out.locals[slot];
        let (n, kind) = match local.ty {
            Ty::Number(kind) if local.mode == Mode::Value => (1, kind),
            Ty::Array(n, kind) => (n, kind),
            _ => {
                return Err(at
                    .error(
                        "E304",
                        "raw access requires an owned integer or a fixed integer array",
                    )
                    .note(local.at, "storage declared here")
                    .help("use the original storage or an ordinary reference"))
            }
        };
        if write && local.mode == Mode::Shared {
            return Err(at
                .error(
                    "E203",
                    "raw address cannot grant write permission on a shared array",
                )
                .note(local.at, "shared array declared here")
                .help("read through a shared pointer or borrow the array exclusively"));
        }
        let width = u64::from(kind.bits() / 8);
        // Divide before comparing. Neither a huge byte offset nor a
        // one-past-the-end address can overflow an addition into range.
        if offset % width != 0 {
            return Err(at
                .error(
                    "E304",
                    format!("byte offset {offset} is not aligned to {width} bytes"),
                )
                .note(local.at, format!("elements have type '{}'", kind.name()))
                .help(format!("use a multiple of {width} within the same storage")));
        }
        let index = offset / width;
        if index >= n as u64 {
            return Err(at
                .error(
                    "E304",
                    format!(
                        "byte offset {offset} is outside the storage of '{}'",
                        local.name
                    ),
                )
                .note(local.at, format!("element count {n}, byte width {width}"))
                .help("select a complete element inside the original allocation"));
        }
        Ok(if matches!(local.ty, Ty::Array(..)) {
            Place::element(slot, Operand::Literal(index as i64))
        } else {
            Place::local(slot)
        })
    }
}

impl Builder<'_> {
    pub(super) fn native_layout(
        &self,
        query: frontend::LayoutQuery,
        path: Path,
        at: Span,
    ) -> Result<usize> {
        use frontend::LayoutQuery::*;
        let slot = self.slot(&path.name, at)?;
        let local = &self.out.locals[slot];
        let unsupported = || {
            at.error(
                "E301",
                "layout query needs an integer, fixed integer array or @repr(C) record",
            )
            .note(local.at, "variable declared here")
            .help("choose a type with a defined native layout")
        };
        let ty = if let Part::Field(name) = path.part {
            let Ty::Record(id, _) = local.ty else { return Err(unsupported()) };
            let layout = self.out.record_fields[id]
                .native
                .as_ref()
                .ok_or_else(unsupported)?;
            let i = self.table.field(local.ty, &name, at)?;
            if matches!(query, Offset) {
                return Ok(layout.offsets[i]);
            }
            layout.members[i]
        } else {
            if matches!(query, Offset) {
                return Err(at
                    .error("E301", "unsafe.Offsetof requires an @repr(C) field")
                    .help("select a field as in unsafe.Offsetof(packet.ID)"));
            }
            local.ty
        };
        let (size, width) = match ty {
            Ty::Number(k) => (k.bits() as usize / 8, k),
            Ty::Array(n, k) => (n * (k.bits() as usize / 8), k),
            Ty::Record(id, _) => {
                let layout = self.out.record_fields[id]
                    .native
                    .as_ref()
                    .ok_or_else(unsupported)?;
                (layout.size, layout.widest)
            }
            _ => return Err(unsupported()),
        };
        Ok(if matches!(query, Size) {
            size
        } else {
            width.bits() as usize / 8
        })
    }
}
