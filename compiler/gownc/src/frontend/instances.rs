// Copyright 2021 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapt the lookup-before-instantiation rule in Go 1.27.5
// src/cmd/compile/internal/types2/instantiate.go to finite domains.
// See ../llvm/scheduler/LICENSE and PATENTS.
use super::*;
use std::collections::HashMap;

type Domains = HashMap<String, Vec<&'static str>>;
const VALUE: &[&str] = &[
    "int", "int8", "int16", "int32", "uint8", "uint16", "uint32", "uint64", "string", "[]byte",
    "[]int",
];

fn kind(name: &str) -> Type {
    match name {
        "[]byte" => Type::Buffer(Element::Byte),
        "[]int" => Type::Buffer(Element::Int),
        _ => Type::Named(name.into()),
    }
}

impl Parser {
    pub(super) fn bound_type(&self) -> Option<&'static str> {
        let (param, ty) = self.instance.as_ref()?;
        self.is(param).then_some(*ty)
    }

    fn argument(&mut self) -> Result<&'static str> {
        if let Some(t) = self.bound_type() {
            self.take();
            return Ok(t);
        }
        if self.eat("[") {
            self.expect("]")?;
            if self.eat("byte") || self.eat("uint8") {
                return Ok("[]byte");
            }
            self.signed_type()?;
            return Ok("[]int");
        }
        if let Some(n) = self.integer() {
            self.take();
            return Ok(n.name());
        }
        if self.eat("string") {
            return Ok("string");
        }
        Err(self.peek().at.error(
            "E102",
            "expected an integer, string, []byte or []int type argument",
        ))
    }

    fn domain(&mut self) -> Result<(String, Vec<&'static str>)> {
        self.expect("[")?;
        let param = self.name()?;
        let mut terms = vec![];
        loop {
            let at = self.peek().at;
            let group = if self.eat("any") {
                VALUE
            } else if self.eat("copyable") {
                &VALUE[..8]
            } else if self.eat("comparable") {
                &VALUE[..9]
            } else if self.eat("owned") {
                &VALUE[8..]
            } else {
                let t = self.argument()?;
                if terms.contains(&t) {
                    return Err(at.error("E102", "duplicate type in record constraint"));
                }
                terms.push(t);
                if !self.eat("|") {
                    break;
                }
                continue;
            };
            for t in group {
                if terms.contains(t) {
                    return Err(at.error("E102", "overlapping record type constraints"));
                }
                terms.push(*t);
            }
            if !self.eat("|") {
                break;
            }
        }
        self.expect("]")?;
        Ok((param, terms))
    }

    // Collect domains before methods, so declaration order does not
    // influence receiver identity. Keep diagnostic positions in the source.
    pub(super) fn domains(&mut self) -> Result<Domains> {
        let start = self.idx;
        let mut domains = Domains::new();
        let mut depth = 0usize;
        while self.peek().kind != Kind::End {
            if depth == 0
                && self.is("type")
                && matches!(
                    self.tokens.get(self.idx + 2).map(|t| &t.kind),
                    Some(Kind::Sym("["))
                )
            {
                let at = self.take().at;
                let name = self.name()?;
                let (_, terms) = self.domain()?;
                if domains.insert(name, terms).is_some() {
                    return Err(at.error("E101", "duplicate generic type"));
                }
            } else {
                match self.take().kind {
                    Kind::Sym("{") => depth += 1,
                    Kind::Sym("}") => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        self.idx = start;
        Ok(domains)
    }

    pub(super) fn records(&mut self, out: &mut Vec<Record>, domains: &Domains) -> Result<()> {
        let start = self.idx;
        if !self.is("type")
            || !matches!(
                self.tokens.get(start + 2).map(|t| &t.kind),
                Some(Kind::Sym("["))
            )
        {
            let record = self.record()?;
            if domains.contains_key(&record.name) {
                return Err(record
                    .at
                    .error("E101", "a record and a generic record cannot share a name"));
            }
            out.push(record);
            return Ok(());
        }
        self.take();
        let name = self.name()?;
        let (param, _) = self.domain()?;
        let Some(args)=domains.get(&name) else{return Err(self.peek().at.error("E102","missing record type declaration"));};
        for &t in args {
            self.idx = start;
            self.instance = Some((param.clone(), t));
            out.push(self.record()?);
            self.instance = None;
        }
        Ok(())
    }

    pub(super) fn record_suffix(&mut self, name: &mut String) -> Result<()> {
        if self.is("[") {
            let at = self.peek().at;
            let Some((_,ty))=self.instance else{return Err(at.error("E102","a generic record cannot have a layout or cleanup annotation"));};
            self.domain()?;
            name.push_str(&format!("[{ty}]"));
        }
        Ok(())
    }

    pub(super) fn methods(&mut self, out: &mut Vec<Function>, domains: &Domains) -> Result<bool> {
        let mark = self.idx;
        if !self.is("func")
            || !matches!(
                self.tokens.get(mark + 1).map(|t| &t.kind),
                Some(Kind::Sym("("))
            )
        {
            return Ok(false);
        }
        self.take();
        self.take();
        self.name()?;
        self.mode();
        let Some(Token{kind:Kind::Id(name),..})=self.tokens.get(self.idx) else{self.idx=mark;return Ok(false)};
        let Some(args)=domains.get(name) else{self.idx=mark;return Ok(false)};
        self.take();
        self.expect("[")?;
        let pos = self.peek().at;
        let param = self.name().map_err(|_| {
            pos.error(
                "E102",
                "bind a type parameter in the receiver, for example Queue[T]",
            )
        })?;
        self.expect("]")?;
        self.expect(")")?;
        for &t in args {
            self.idx = mark;
            self.instance = Some((param.clone(), t));
            out.push(self.function(Linkage::Internal)?);
            self.instance = None;
        }
        Ok(true)
    }

    pub(super) fn parameter(&mut self) -> Option<Type> {
        let t = self.bound_type()?;
        self.take();
        Some(kind(t))
    }

    pub(super) fn specialize_name(&mut self, name: &mut String) -> Result<()> {
        if self.eat("[") {
            let t = self.argument()?;
            self.expect("]")?;
            name.push_str(&format!("[{t}]"));
        }
        Ok(())
    }

    pub(super) fn literal_argument(&self, start: usize) -> bool {
        let token = |i: usize| self.tokens.get(i).map(|t| &t.kind);
        if token(start) != Some(&Kind::Sym("[")) {
            return false;
        }
        let end = start
            + if token(start + 1) == Some(&Kind::Sym("[")) {
                4
            } else {
                2
            };
        token(end) == Some(&Kind::Sym("]")) && token(end + 1) == Some(&Kind::Sym("{"))
    }
}
