//! Select a nominal destination for json.Unmarshal. Generated decoders pass
//! through the ordinary parser, signature checks, borrow checker and cleanup.
use super::*;
use std::fmt::Write;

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

impl Builder<'_> {
    pub(super) fn json_destination(&self, args: &[Expr]) -> Option<usize> {
        let [_, dst] = args else { return None };
        let (Value::Address(p, _) | Value::Read(p)) = &dst.kind else { return None };
        if !matches!(p.part, Part::Whole) {
            return None;
        }
        let slot = *self.vars.get(&p.name)?;
        self.out.locals[slot].ty.record_id()
    }
}

// A private scope keeps scanner helpers inaccessible to user code and prevents
// collisions between compiler-generated locals and user-defined symbols.
pub(super) fn decoders(
    table: &Table,
    records: &[frontend::Record],
    bundled: &[Function],
    result: &mut Vec<Function>,
) -> Result<()> {
    let calls: HashSet<_> = result
        .iter()
        .flat_map(|f| &f.code)
        .filter_map(|inst| {
            if let Action::Call(_, name, _) = &inst.op {
                Some(name.clone())
            } else {
                None
            }
        })
        .collect();
    let mut private = Table {
        options: table.options,
        fields: table.fields.clone(),
        record_base: table.record_base,
        record_fields: table.record_fields.clone(),
        ..Table::default()
    };
    private.packages.insert("json".into(), "json".into());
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
    for record in records {
        let ty = table.types[&record.name];
        let symbol = name(ty.record_id().unwrap());
        if !calls.contains(&symbol) {
            continue;
        }
        private.types.insert("Target".into(), ty);
        private.functions.insert(symbol.clone(), signature(ty));
        let mut decoder = frontend::parse(&source(record), true)?.functions.remove(0);
        decoder.name = symbol;
        result.push(lower_body(decoder, &private)?);
    }
    Ok(())
}

fn source(record: &frontend::Record) -> String {
    let mut code = String::from(
        r#"package adapter

func decode(data &[]byte, dst &mut Target) error {
    var parsed Target
    i := json.skip(data, 0)
    if json.at(data, i) != 123 { return json.malformed() }
    i = json.skip(data, i + 1)
    if json.at(data, i) != 125 {
        for {
            key, after, err := json.text(data, i)
            if err != nil { return err }
            i = json.skip(data, after)
            if json.at(data, i) != 58 { return json.malformed() }
            i = json.skip(data, i + 1)
            matched := false
"#,
    );
    // The frontend restricts names to identifiers and keys to ASCII letters,
    // digits, dots, underscores and hyphens. No source fragments are accepted.
    for field in &record.fields {
        let parser = if field.kind == frontend::FieldKind::String {
            "text"
        } else {
            "number"
        };
        writeln!(
            code,
            r#"            if key == "{}" {{
                value, end, failure := json.{parser}(data, i)
                if failure != nil {{ return failure }}
                parsed.{} = value
                i = end
                matched = true
            }}"#,
            field.key, field.name
        )
        .unwrap();
    }
    code.push_str(
        r#"            if !matched { return json.malformed() }
            i = json.skip(data, i)
            if json.at(data, i) == 125 { break }
            if json.at(data, i) != 44 { return json.malformed() }
            i = json.skip(data, i + 1)
        }
    }
    if json.skip(data, i + 1) != len(data) { return json.malformed() }
    *dst = parsed
    return nil
}
"#,
    );
    code
}
