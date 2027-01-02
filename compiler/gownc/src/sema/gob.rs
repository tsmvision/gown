//! Bind gob's two generic methods to checked, private Gown implementations.
//! A handle owns no state beyond the exclusive loan of its endpoint.
use super::*;

impl Table {
    pub(super) fn gob_signatures(&mut self) {
        self.types.insert("gob.Encoder".into(), Ty::GobEncoder);
        self.types.insert("gob.Decoder".into(), Ty::GobDecoder);
        self.register(
            "gob.NewEncoder",
            &[(Mode::Unique, Ty::IO_WRITER)],
            &[Ty::GobEncoder],
        );
        self.register(
            "gob.NewDecoder",
            &[(Mode::Unique, Ty::READER)],
            &[Ty::GobDecoder],
        );
    }
}

impl Builder<'_> {
    pub(super) fn gob_adapter(
        &self,
        name: &mut String,
        args: &[Expr],
        at: Span,
    ) -> Result<Signature> {
        let decode = name == "gob.Decoder.Decode";
        let [_, input] = args else {
            return Err(at.error("E102", format!("'{name}' expects one argument")));
        };
        let Some(ty) = self.argument_type(input) else {
            return Err(input.at.error("E102", "expected a named gob value"));
        };
        let Some((_, suffix)) = crate::GOB_VALUES.iter().find(|(kind, _)| *kind == ty) else {
            return Err(input.at.error("E102", "unsupported gob value type")
                .help("use bool, a signed or unsigned integer, float32, float64, string or []byte"));
        };
        if decode && ty.needs_release() && !self.owns_destination(input) {
            return Err(input
                .at
                .error("E102", "gob replacement requires a whole owned destination")
                .help("use &mut on an owner, then borrow it after decoding"));
        }
        name.push_str(suffix);
        let (receiver, mode) = if decode {
            (Ty::GobDecoder, Mode::Unique)
        } else {
            (Ty::GobEncoder, Mode::Shared)
        };
        Ok(Signature {
            args: vec![(Mode::Unique, receiver), (mode, ty)],
            ret: vec![Ty::Error],
        })
    }
}
