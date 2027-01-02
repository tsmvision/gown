// Copyright 2010 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapted object and array traversal from Go 1.27.5 src/encoding/json/decode.go.
// See ../llvm/scheduler/LICENSE and PATENTS.
//! Build checked Gown adapters in a private scope. Every temporary owner
//! follows the same cleanup and borrow rules as a handwritten program.
use super::*;
use std::fmt::Write;

pub(super) const WORD: &str = "json.Unmarshal.word";
pub(super) fn name(id: usize) -> String {
    format!("json.Unmarshal.record{id}")
}

pub(super) fn signature(ty: Ty) -> Signature {
    Signature {
        args: vec![
            (Mode::Shared, Ty::Buffer(Element::Byte)),
            (Mode::Unique, ty),
        ],
        ret: vec![Ty::Error],
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Decode,
    Encode,
    EncodeIndented,
}

impl Operation {
    fn for_method(name: &str) -> Option<Self> {
        match name {
            "Unmarshal" | "UnmarshalRequired" => Some(Self::Decode),
            "Marshal" => Some(Self::Encode),
            "MarshalIndent" => Some(Self::EncodeIndented),
            _ => None,
        }
    }

    fn input(self) -> usize {
        usize::from(self == Self::Decode)
    }

    fn arity(self) -> usize {
        match self {
            Self::Decode => 2,
            Self::Encode => 1,
            Self::EncodeIndented => 3,
        }
    }

    fn adapter(self, ty: Ty) -> Signature {
        if self == Self::Decode {
            return signature(ty);
        }
        let mut args = vec![(Mode::Shared, ty)];
        if self == Self::EncodeIndented {
            args.extend([(Mode::Shared, Ty::String); 2]);
        }
        Signature {
            args,
            ret: vec![Ty::Buffer(Element::Byte), Ty::Error],
        }
    }
}

pub(super) fn supported(table: &Table, ty: Ty) -> bool {
    match ty {
        Ty::String | Ty::INT | Ty::UINT32 | Ty::Buffer(_) | Ty::Array(_, Integer::Int) => true,
        Ty::Record(id, _) | Ty::OwnedRecord(id, _) => {
            id >= table.record_base && table.functions.contains_key(&name(id))
        }
        Ty::Map(m) => m.key == crate::maps::Key::Text && supported(table, m.item.ty()),
        Ty::Owners(k, None) => supported(table, k.ty()),
        _ => false,
    }
}

// A slice occupies only three words in its parent, but an adapter also
// expands the element's fields. Bound repeated branches before generating
// source. Inline children are already included in the parent's word count.
fn fits_adapter(table: &Table, ty: Ty, inline: bool, remaining: &mut usize) -> bool {
    match ty {
        Ty::Owners(k, None) => fits_adapter(table, k.ty(), false, remaining),
        Ty::Map(m) => fits_adapter(table, m.item.ty(), false, remaining),
        Ty::Record(id, _) | Ty::OwnedRecord(id, _) => {
            let info = &table.record_fields[id];
            if !inline {
                let Some(left) = remaining.checked_sub(info.words.max(1)) else { return false };
                *remaining = left;
            }
            info.nested
                .iter()
                .all(|child| fits_adapter(table, *child, true, remaining))
        }
        _ => true,
    }
}

fn suffix(ty: Ty) -> String {
    match ty {
        Ty::String => "string".into(),
        Ty::INT => "int".into(),
        Ty::UINT32 => "word".into(),
        Ty::Array(n, Integer::Int) => format!("ints{n}"),
        Ty::Buffer(Element::Byte) => "bytes".into(),
        Ty::Buffer(Element::Int) => "ints".into(),
        Ty::Owners(k, None) => format!("slice.{}", suffix(k.ty())),
        Ty::Map(m) => format!("map.{}", suffix(m.item.ty())),
        _ => format!("record{}", ty.record_id().unwrap()),
    }
}

impl Builder<'_> {
    pub(super) fn json_adapter(
        &self,
        func: &mut String,
        args: &[Expr],
        at: Span,
    ) -> Result<Option<Signature>> {
        let Some(op) = func.strip_prefix("json.").and_then(Operation::for_method) else { return Ok(None) };
        let index = op.input();
        if args.len() != op.arity() {
            return Err(at.error("E102", format!("'{func}' expects {} arguments", op.arity())));
        }
        let input = &args[index];
        let Some(ty)=self.argument_type(input) else{
            if func=="json.Unmarshal"{return Ok(None)}
            return Err(input.at.error("E102","expected a named JSON value"));
        };
        if func == "json.Unmarshal" && matches!(ty, Ty::INT | Ty::UINT32) {
            if ty == Ty::UINT32 {
                *func = WORD.into();
            }
            return Ok(None);
        }
        if matches!(ty.record_id(),Some(id) if id<self.table.record_base) {
            return Err(input
                .at
                .error(
                    "E102",
                    "JSON record decoding requires the declaring package",
                )
                .help("define a conversion alongside the struct and call it here"));
        }
        if !supported(self.table, ty) {
            return Err(input
                .at
                .error(
                    "E102",
                    "unsupported JSON shape, file handle or cleanup method",
                )
                .help(
                    "use signed integers, uint32, strings, arrays, string-key maps or data records",
                ));
        }
        let mut remaining = 8192;
        if !fits_adapter(self.table, ty, false, &mut remaining) {
            return Err(input
                .at
                .error("E102", "expanded JSON record exceeds 8192 storage words")
                .help("encode or decode one layer of the record at a time"));
        }
        if op == Operation::Decode && ty.record_id().is_none() && ty.needs_release() {
            let owner = match &input.kind {
                Value::Address(p, true) if matches!(p.part, Part::Whole | Part::Field(_)) => {
                    self.out.locals[self.vars[&p.name]].mode == Mode::Value
                }
                _ => false,
            };
            if !owner {
                return Err(input
                    .at
                    .error(
                        "E102",
                        "JSON replacement requires a whole owned destination",
                    )
                    .help("use &mut on an owner, then borrow it after decoding"));
            }
        }
        *func = format!("{func}.{}", suffix(ty));
        Ok(Some(op.adapter(ty)))
    }
}

// Generate only the adapters used in reachable source bodies, sorted by symbol.
pub(super) fn decoders(
    table: &Table,
    records: &[frontend::Record],
    bundled: &[Function],
    result: &mut Vec<Function>,
) -> Result<()> {
    let mut requested = std::collections::BTreeMap::new();
    for f in result.iter() {
        for inst in &f.code {
            let Action::Call(_,symbol,args)=&inst.op else{continue};
            if symbol == WORD {
                continue;
            }
            let Some((method, _)) = symbol.strip_prefix("json.").and_then(|s| s.split_once('.')) else { continue };
            let Some(op) = Operation::for_method(method) else { continue };
            let ty = match args[op.input()] {
                Argument::Borrow(place, ..) => f.ty(place),
                Argument::StaticString(_) => Ty::String,
                _ => unreachable!("checked JSON argument"),
            };
            requested.insert(symbol.clone(), (ty, op));
        }
    }
    if requested.is_empty() {
        return Ok(());
    }
    let mut private = Table {
        options: table.options,
        fields: table.fields.clone(),
        record_base: table.record_base,
        record_fields: table.record_fields.clone(),
        ..Table::default()
    };
    private.packages.insert("json".into(), "json".into());
    private.functions.insert(
        "json.issue".into(),
        Signature {
            args: vec![(Mode::Value, Ty::TextLiteral)],
            ret: vec![Ty::Error],
        },
    );
    for f in bundled.iter().filter(|f| f.name.starts_with("json.")) {
        private.functions.insert(
            f.name.clone(),
            Signature {
                args: f.locals[..f.params]
                    .iter()
                    .map(|l| (l.mode, l.ty))
                    .collect(),
                ret: f.ret.clone(),
            },
        );
    }
    for (symbol, (ty, op)) in requested {
        let mut gen = Generator {
            records,
            table,
            code: String::new(),
            seq: 0,
            required: symbol.starts_with("json.UnmarshalRequired."),
            aliases: vec![],
        };
        match op {
            Operation::Decode => gen.unmarshal(ty),
            Operation::Encode | Operation::EncodeIndented => {
                gen.marshal(ty, op == Operation::EncodeIndented)
            }
        }
        private.json_output_slot =
            (op == Operation::Decode && ty.record_id().is_none() && ty.needs_release())
                .then_some(1);
        private.types.insert("Target".into(), ty);
        private.types.extend(gen.aliases);
        private.functions.insert(symbol.clone(), op.adapter(ty));
        let mut function = frontend::parse(&gen.code, true)?.functions.remove(0);
        function.name = symbol;
        result.push(lower_body(
            function,
            &private,
            &mut Tasks::default(),
            vec![],
            None,
        )?);
    }
    Ok(())
}

struct Generator<'a> {
    records: &'a [frontend::Record],
    table: &'a Table,
    code: String,
    seq: usize,
    required: bool,
    aliases: Vec<(String, Ty)>,
}

impl<'a> Generator<'a> {
    fn next(&mut self) -> usize {
        self.seq += 1;
        self.seq
    }
    fn record(&self, ty: Ty) -> &'a frontend::Record {
        &self.records[ty.record_id().unwrap() - self.table.record_base]
    }
    // Read the resolved field type rather than repeating syntax resolution.
    // Layout groups fields by storage kind, while JSON follows declaration order.
    fn field(&self, ty: Ty, field: &frontend::Field) -> Ty {
        let id = ty.record_id().unwrap();
        let index = self.table.fields[id][&field.name];
        self.table.record_fields[id].member(ty, index)
    }
    fn local(&mut self, ty: Ty) -> String {
        let n = self.next();
        self.aliases.push((format!("T{n}"), ty));
        writeln!(self.code, "var v{n} T{n}").unwrap();
        format!("v{n}")
    }
    fn marshal(&mut self, ty: Ty, indent: bool) {
        self.code
            .push_str("package adapter\nfunc marshal(src &Target");
        if indent {
            self.code.push_str(", prefix, indent &string");
        }
        self.code.push_str(") ([]byte,error){\nvar out []byte\n");
        self.write_value(
            ty,
            if matches!(ty, Ty::Number(_)) {
                "*src"
            } else {
                "src"
            },
        );
        if indent {
            self.code
                .push_str("return json.indentEncoded(out,prefix,indent)\n}\n");
        } else {
            self.code.push_str("return out,nil\n}\n");
        }
    }
    fn write_value(&mut self, ty: Ty, src: &str) {
        let n = self.next();
        match ty {
            Ty::String => writeln!(self.code, "out=json.quote(out,{src})").unwrap(),
            Ty::Number(_) => writeln!(self.code, "out=json.decimal(out,int({src}))").unwrap(),
            Ty::Record(..) | Ty::OwnedRecord(..) => {
                writeln!(self.code, "out=append(out,123)").unwrap();
                for (i, field) in self.record(ty).fields.iter().enumerate() {
                    if i != 0 {
                        self.code.push_str("out=append(out,44)\n");
                    }
                    writeln!(
                        self.code,
                        "out=json.quote(out,\"{}\")\nout=append(out,58)",
                        field.key
                    )
                    .unwrap();
                    let value = format!("{src}.{}", field.name);
                    let ft = self.field(ty, field);
                    if matches!(ft, Ty::String | Ty::Number(_)) {
                        self.write_value(ft, &value)
                    } else {
                        writeln!(self.code, "f{n}x{i}:=&{value}").unwrap();
                        self.write_value(ft, &format!("f{n}x{i}"));
                    }
                }
                self.code.push_str("out=append(out,125)\n");
            }
            Ty::Buffer(_) | Ty::Owners(_, None) | Ty::Array(..) => {
                writeln!(self.code,"out=append(out,91)\nfor j{n},v{n}:=range {src}{{\nif j{n}!=0{{out=append(out,44)}}").unwrap();
                let item = if let Ty::Owners(item, None) = ty {
                    item.ty()
                } else {
                    Ty::INT
                };
                self.write_value(item, &format!("v{n}"));
                self.code.push_str("}\nout=append(out,93)\n");
            }
            Ty::Map(m) => {
                writeln!(
                    self.code,
                    "out=append(out,123)
var keys{n} []string
for k{n}:=range {src}{{keys{n}=append(keys{n},json.dupKey(k{n}))}}
order{n}:=json.keyOrder(keys{n})
for j{n},index{n}:=range order{n}{{
if j{n}!=0{{out=append(out,44)}}
key{n}:=&keys{n}[index{n}]
out=json.quote(out,key{n})
out=append(out,58)
v{n}:={src}[key{n}]"
                )
                .unwrap();
                self.write_value(m.item.ty(), &format!("v{n}"));
                self.code.push_str("}\nout=append(out,125)\n");
            }
            _ => unreachable!("JSON target"),
        }
    }
    fn unmarshal(&mut self, ty: Ty) {
        self.code.push_str("package adapter\nfunc decode(data &[]byte,dst &mut Target) error {\ni:=json.skip(data,0)\n");
        let var = self.read_value(ty, "$");
        self.code.push_str("if json.skip(data,i)!=len(data){return json.issue(\"syntax|$|invalid JSON object\")}\n");
        if matches!(ty, Ty::Array(..)) {
            writeln!(self.code, "for j:=0;j<len({var});j++{{dst[j]={var}[j]}}").unwrap();
        } else {
            writeln!(self.code, "*dst={var}").unwrap()
        }
        self.code.push_str("return nil\n}\n");
    }

    fn read_value(&mut self, ty: Ty, path: &str) -> String {
        let n = self.next();
        let syntax = format!("json.issue(\"syntax|{path}|invalid JSON object\")");
        let issue = format!("json.issue(\"value|{path}|invalid JSON value\")");
        let v = match ty {
            Ty::String | Ty::Number(_) => {
                let (parser, text) = match ty {
                    Ty::String => ("text", "invalid JSON object"),
                    Ty::UINT32 => ("word", "expected one unsigned 32-bit JSON integer"),
                    _ => ("number", "expected one signed JSON integer"),
                };
                writeln!(self.code,"v{n},end{n},err{n}:=json.{parser}(data,i)\nif err{n}!=nil{{return json.issue(\"value|{path}|{text}\")}}\ni=end{n}").unwrap();
                return format!("v{n}");
            }
            _ => self.local(ty),
        };
        match ty {
            Ty::Map(_) | Ty::Record(..) | Ty::OwnedRecord(..) => {
                if self.required && ty.record_id().is_some() {
                    for j in 0..self.record(ty).fields.len() {
                        writeln!(self.code, "seen{n}x{j}:=false").unwrap()
                    }
                }
                writeln!(
                    self.code,
                    "if json.at(data,i)!=123{{return {issue}}}
i=json.skip(data,i+1)
if json.at(data,i)!=125{{
for{{
key{n},after{n},e{n}:=json.text(data,i)
if e{n}!=nil{{return {syntax}}}
i=json.skip(data,after{n})
if json.at(data,i)!=58{{return {syntax}}}
i=json.skip(data,i+1)"
                )
                .unwrap();
                if let Ty::Map(m) = ty {
                    let item = self.read_value(m.item.ty(), &format!("{path}.*"));
                    writeln!(self.code, "{v}[key{n}]={item}").unwrap();
                } else {
                    writeln!(self.code, "matched{n}:=false").unwrap();
                    for (i, f) in self.record(ty).fields.iter().enumerate() {
                        writeln!(self.code, "if key{n}==\"{}\"{{", f.key).unwrap();
                        let value =
                            self.read_value(self.field(ty, f), &format!("{path}.{}", f.key));
                        writeln!(self.code, "{v}.{}={value}\nmatched{n}=true", f.name).unwrap();
                        if self.required {
                            writeln!(self.code, "seen{n}x{i}=true").unwrap()
                        }
                        self.code.push_str("}\n");
                    }
                    writeln!(self.code, "if !matched{n}{{return {syntax}}}").unwrap();
                }
                writeln!(
                    self.code,
                    "i=json.skip(data,i)
if json.at(data,i)==125{{break}}
if json.at(data,i)!=44{{return {syntax}}}
i=json.skip(data,i+1)
}}
}}
i++"
                )
                .unwrap();
                if self.required && ty.record_id().is_some() {
                    for (j, f) in self.record(ty).fields.iter().enumerate() {
                        writeln!(self.code,"if !seen{n}x{j}{{return json.issue(\"missing|{path}.{}|missing JSON field\")}}",f.key).unwrap()
                    }
                }
            }
            Ty::Buffer(_) | Ty::Array(..) | Ty::Owners(_, None) => {
                writeln!(
                    self.code,
                    "if json.at(data,i)!=91{{return {issue}}}
i=json.skip(data,i+1)
count{n}:=0
if json.at(data,i)!=93{{
for{{"
                )
                .unwrap();
                let item = if let Ty::Owners(k, None) = ty {
                    k.ty()
                } else {
                    Ty::INT
                };
                let val = self.read_value(item, &format!("{path}[]"));
                if let Ty::Buffer(Element::Byte) = ty {
                    writeln!(self.code, "if {val}<0||{val}>255{{return {issue}}}").unwrap();
                }
                if matches!(ty, Ty::Array(..)) {
                    writeln!(
                        self.code,
                        "if count{n}>=len({v}){{return {issue}}}\n{v}[count{n}]={val}"
                    )
                    .unwrap();
                } else {
                    writeln!(self.code, "{v}=append({v},{val})").unwrap()
                }
                writeln!(
                    self.code,
                    "count{n}++
i=json.skip(data,i)
if json.at(data,i)==93{{break}}
if json.at(data,i)!=44{{return {syntax}}}
i=json.skip(data,i+1)
}}
}}
i++"
                )
                .unwrap();
                if matches!(ty, Ty::Array(..)) {
                    writeln!(self.code, "if count{n}!=len({v}){{return {issue}}}").unwrap();
                }
            }
            _ => unreachable!("JSON target"),
        }
        v
    }
}
