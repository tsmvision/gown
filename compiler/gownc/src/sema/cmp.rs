//! Evaluate all cmp.Or inputs once before reducing them with the bundled
//! Go-derived helpers. Ordinary scalar calls need no heap allocation.
use super::*;

// Only direct calls can reach these private reducers. Avoid linking string
// and slice storage into a program that uses scalar comparisons alone.
pub(super) fn retain_reducers(functions: &mut Vec<Function>) {
    let helper = |name: &str| name.starts_with("cmp.or") || name == "cmp.zeroText";
    let mut used = HashSet::new();
    for inst in functions.iter().flat_map(|f| &f.code) {
        if let Action::Call(_, name, _) = &inst.op {
            if helper(name) {
                used.insert(name.clone());
            }
        }
    }
    functions.retain(|f| !helper(&f.name) || used.contains(&f.name));
}

impl Builder<'_> {
    pub(super) fn compare_or(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "cmp.Or requires a synchronous call"));
        }
        let explicit = match name.strip_prefix("Or.") {
            None => None,
            Some("int" | "int64") => Some(Ty::INT),
            Some("uint32") => Some(Ty::UINT32),
            Some("bool") => Some(Ty::Bool),
            Some("string") => Some(Ty::String),
            _ => return Err(at.error("E102", "cmp.Or supports int, uint32, bool and string")),
        };
        if args.is_empty() {
            let Some(ty) = explicit else {
                return Err(at.error("E102", "cannot infer the type of cmp.Or without arguments")
                    .help("specify a type, for example cmp.Or[int]()"));
            };
            if ty == Ty::String {
                self.table.require_alloc(at)?;
                let t = self.temp();
                self.emit(
                    at,
                    Action::Call(vec![(t, ty)], "cmp.zeroText".into(), vec![]),
                );
                return Ok(CallResult::Value(Operand::Temp(t), ty));
            }
            return Ok(CallResult::Value(Operand::Literal(0), ty));
        }
        let mut values = Vec::with_capacity(args.len());
        let mut expected = explicit;
        let count = args.len();
        for arg in args {
            let pos = arg.at;
            if let Value::Spread(source) = arg.kind {
                if count != 1 {
                    return Err(pos.error(
                        "E102",
                        "cmp.Or expects a single expanded slice or individual arguments",
                    ));
                }
                let (value, ty) = self.value(*source)?;
                let (symbol, element) = match ty {
                    Ty::Buffer(Element::Int) => ("cmp.orInts", Ty::INT),
                    Ty::Owners(crate::OwnedItem::Text, None) => ("cmp.orTexts", Ty::String),
                    _ => {
                        return Err(
                            pos.error("E102", "cmp.Or expects []int or []string before '...'")
                        )
                    }
                };
                if matches!(expected, Some(want) if want != element) {
                    return Err(pos.error(
                        "E102",
                        "cmp.Or slice elements disagree with the specified type",
                    ));
                }
                let t = self.temp();
                self.emit(
                    at,
                    Action::Call(
                        vec![(t, element)],
                        symbol.into(),
                        vec![Argument::Value(value, ty, pos)],
                    ),
                );
                return Ok(CallResult::Value(Operand::Temp(t), element));
            }
            let (value, ty) = match expected {
                Some(ty) => (self.expected(arg, ty)?, ty),
                None => self.value(arg)?,
            };
            if !matches!(ty, Ty::INT | Ty::UINT32 | Ty::Bool | Ty::String) {
                return Err(pos.error("E102", "cmp.Or supports int, uint32, bool and string"));
            }
            expected = Some(ty);
            values.push((value, pos));
        }
        let ty = expected.unwrap();
        let combine = match ty {
            Ty::INT => "cmp.orInt",
            Ty::UINT32 => "cmp.orUint32",
            Ty::Bool => "cmp.orBool",
            Ty::String => "cmp.orText",
            _ => unreachable!(),
        };
        let mut iter = values.into_iter();
        let (mut result, mut pos) = iter.next().unwrap();
        for (value, p) in iter {
            let t = self.temp();
            self.emit(
                at,
                Action::Call(
                    vec![(t, ty)],
                    combine.into(),
                    vec![
                        Argument::Value(result, ty, pos),
                        Argument::Value(value, ty, p),
                    ],
                ),
            );
            result = Operand::Temp(t);
            pos = at;
        }
        Ok(CallResult::Value(result, ty))
    }
}
