//! Owner collections never load an element as a plain copy. A slice
//! removal shifts the tail. A fixed slot must be initialized again.
use super::*;
use crate::OwnedItem;

impl Builder<'_> {
    pub(super) fn new_owners(
        &mut self,
        spec: Type,
        args: Vec<Expr>,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        let ty = self.table.resolve(&spec, at)?;
        let Ty::Owners(item,None)=ty else {unreachable!()};
        if !(1..=2).contains(&args.len()) {
            return Err(at.error("E102", "make needs a zero length and optional capacity"));
        }
        let mut args = args.into_iter();
        let size = args.next().unwrap();
        let pos = size.at;
        let n = self.expected(size, Ty::INT)?;
        if !matches!(n, Operand::Literal(0)) {
            return Err(pos
                .error(
                    "E209",
                    "an owner slice must start empty or supply each element",
                )
                .help("use make with length 0 and append initialized values"));
        }
        let cap = if let Some(e) = args.next() {
            self.expected(e, Ty::INT)?
        } else {
            n
        };
        let t = self.temp();
        self.emit(at, Action::NewOwners(t, item, n, cap));
        Ok((Operand::Temp(t), ty))
    }

    pub(super) fn owners_literal(
        &mut self,
        spec: Type,
        items: Vec<Expr>,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        let ty = self.table.resolve(&spec, at)?;
        let Ty::Owners(item,size)=ty else {unreachable!()};
        if let Some(n) = size {
            if n != items.len() {
                return Err(at.error(
                    "E209",
                    format!("expected {n} initialized elements, got {}", items.len()),
                ));
            }
        }
        let n = Operand::Literal(items.len() as i64);
        let t = self.temp();
        self.emit(at, Action::NewOwners(t, item, n, n));
        let slot = self.out.locals.len();
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty,
            mode: Mode::Value,
        });
        self.emit(at, Action::Store(Place::local(slot), Operand::Temp(t)));
        for (i, e) in items.into_iter().enumerate() {
            let pos = e.at;
            let value = self.expected(e, item.ty())?;
            self.emit(
                pos,
                Action::Store(Place::element(slot, Operand::Literal(i as i64)), value),
            );
        }
        let result = self.temp();
        self.emit(at, Action::Move(result, slot));
        Ok((Operand::Temp(result), ty))
    }

    pub(super) fn append_owners(
        &mut self,
        owner: Expr,
        item: OwnedItem,
        args: impl Iterator<Item = Expr>,
        at: Span,
    ) -> Result<(Operand, Ty)> {
        let mut values = vec![];
        for e in args {
            values.push((e.at, self.expected(e, item.ty())?));
        }
        let (mut old, ty) = self.value(owner)?;
        for (pos, x) in values {
            let t = self.temp();
            self.emit(pos, Action::PushOwner(t, item, old, x));
            old = Operand::Temp(t);
        }
        debug_assert!(
            matches!(ty, Ty::Owners(_, None)),
            "checked append at {at:?}"
        );
        Ok((old, ty))
    }

    // Evaluate the replacement before touching storage. The two final
    // actions exchange ownership without cloning or leaving a hole.
    pub(super) fn exchange(
        &mut self,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) || args.len() != 3 {
            return Err(at.error("E102","slices.Exchange requires an exclusive slice, an index and its replacement in a direct call"));
        }
        let mut args = args.into_iter();
        let source = args.next().unwrap();
        let pos = source.at;
        let (arg, ty) = self.borrow_argument(source, Mode::Unique, None, false)?;
        let Argument::Borrow(p,true,_)=arg else{unreachable!()};
        let item = match ty {
            Ty::Owners(k, None) => k.ty(),
            Ty::Buffer(Element::Int) => Ty::INT,
            _ => return Err(pos.error("E102", "slices.Exchange accepts []int or an owner slice")),
        };
        let view = self.inline_view(p, ty, None, Mode::Unique, pos);
        let index = args.next().unwrap();
        let pos = index.at;
        let i = self.wide_integer(index)?;
        let replacement = self.expected(args.next().unwrap(), item)?;
        let elem = Place::element(view, i);
        let old = self.load(elem, pos);
        self.emit(pos, Action::Store(elem, replacement));
        Ok(CallResult::Value(old, item))
    }
    pub(super) fn owner_source(&self, args: &[Expr]) -> Option<Place> {
        let path = match &args.first()?.kind {
            Value::Read(path) | Value::Address(path, _) => path,
            _ => return None,
        };
        let &slot = self.vars.get(&path.name)?;
        let place = match &path.part {
            Part::Whole => Place::local(slot),
            Part::Field(field) => {
                let index = self
                    .table
                    .field(self.out.locals[slot].ty, field, args[0].at)
                    .ok()?;
                Place::element(slot, Operand::Literal(index as i64))
            }
            _ => return None,
        };
        matches!(self.out.ty(place), Ty::Owners(..)).then_some(place)
    }
    pub(super) fn owners_operation(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        if !matches!(site, CallSite::Direct) {
            return Err(at.error("E205", "owner collection operations require a direct call"));
        }
        let source = self.owner_source(&args).unwrap();
        let kind = self.out.ty(source);
        let slot = source.slot;
        let Ty::Owners(item,size)=kind else {unreachable!()};
        let t = self.temp();
        if name == "Clone" {
            if args.len() != 1 || matches!(args[0].kind, Value::Address(_, true)) {
                return Err(at.error("E102", "slices.Clone requires one shared collection"));
            }
            let slot = if source.index.is_some() {
                self.inline_view(source, kind, None, Mode::Shared, args[0].at)
            } else {
                slot
            };
            self.emit(at, Action::CloneOwners(t, slot));
            return Ok(CallResult::Value(Operand::Temp(t), kind));
        }
        if size.is_some() {
            return Err(at
                .error("E102", "slices.Take requires a growable slice")
                .help("use a constant index to move an element from a fixed array"));
        }
        if args.len() != 2
            || !matches!(args[0].kind, Value::Address(_, true))
            || self.out.locals[slot].mode != Mode::Value
        {
            return Err(at
                .error(
                    "E203",
                    "slices.Take requires an exclusive owner and one index",
                )
                .help("use slices.Take(&mut items, index)"));
        }
        // Project a record field into a temporary borrow of the descriptor.
        // The parent still owns the shortened slice after Take.
        let slot = if source.index.is_some() {
            self.inline_view(source, kind, None, Mode::Unique, args[0].at)
        } else {
            slot
        };
        let e = args.into_iter().nth(1).unwrap();
        let pos = e.at;
        let i = self.wide_integer(e)?;
        self.emit(pos, Action::TakeOwner(t, Place::element(slot, i)));
        Ok(CallResult::Value(Operand::Temp(t), item.ty()))
    }
}
