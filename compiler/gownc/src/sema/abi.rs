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
        if let Some(field) = record
            .fields
            .iter()
            .find(|f| !matches!(f.kind, frontend::FieldKind::Integer(_)))
        {
            return Err(field
                .at
                .error("E301", "an owned field cannot cross the C layout boundary")
                .help("use int, int64 or uint32 fields in @repr(C) structs"));
        }
        // The backend uses an unpacked struct in source order. The target
        // data layout determines the padding between and after fields.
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
