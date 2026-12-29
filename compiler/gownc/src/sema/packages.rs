//! Resolve bundled packages and materialize scalar generic instances before typing bodies.
use super::*;
use crate::frontend::Function as Decl;

impl Table {
    pub(super) fn import(&mut self, imports: Vec<(String, Span)>) -> Result<Vec<Function>> {
        let mut result = vec![];
        for (path, at) in imports {
            if !self.packages.insert(path.clone()) {
                return Err(at.error("E101", "duplicate package import"));
            }
            let source = match path.as_str() {
                "cmp" => continue,
                "slices" => include_str!("../../../../library/slices/slices.gown"),
                _ => return Err(at.error("E101", format!("unknown package '{path}'"))),
            };
            self.require_alloc(at)?;
            // Package bodies have their own scope. Only their public signatures
            // participate in argument lowering in the importing file.
            let module = frontend::parse(source, true)?;
            let mut functions = lower(
                module,
                Options {
                    library: true,
                    ..self.options
                },
            )?;
            for f in &mut functions {
                let public = f.name.starts_with(|c: char| c.is_ascii_uppercase());
                f.name = format!("{path}.{}", f.name);
                for inst in &mut f.code {
                    if let Action::Call(_, name, _) = &mut inst.op {
                        *name = format!("{path}.{name}");
                    }
                }
                if public {
                    let args = f.locals[..f.params]
                        .iter()
                        .map(|p| (p.mode, p.ty))
                        .collect();
                    self.functions
                        .insert(f.name.clone(), Signature { args, ret: f.ret });
                }
            }
            result.extend(functions);
        }
        Ok(result)
    }

    // The current constraint domain is finite. Check every supported
    // specialization once so even unused ill-typed bodies are diagnosed.
    pub(super) fn specialize(&mut self, decls: Vec<Decl>) -> Result<Vec<Decl>> {
        let mut expanded = vec![];
        for mut f in decls {
            let Some((param,constraint))=f.generic.take() else{
                expanded.push(f);
                continue;
            };
            if f.linkage != Linkage::Internal
                || f.receiver.is_some()
                || f.args.is_empty()
                || !matches!(&f.ret,Some(Type::Named(name)) if name==&param)
                || f.args.iter().any(|p| {
                    p.mode != Mode::Value || !matches!(&p.ty,Type::Named(name) if name==&param)
                })
            {
                return Err(f.at.error(
                    "E102",
                    "generic functions require value arguments and a result of the type parameter",
                ));
            }
            if f.name == "main"
                || builtin(&f.name)
                || self.types.contains_key(&f.name)
                || self.packages.contains(&f.name)
                || !self.generics.insert(f.name.clone())
            {
                return Err(f
                    .at
                    .error("E101", "duplicate or reserved generic function name"));
            }
            let types: &[&str] = match constraint.as_str() {
                "any" => &["int", "bool"],
                "cmp.Ordered" if self.packages.contains("cmp") => &["int"],
                "cmp.Ordered" => {
                    return Err(f.at.error("E101", "import cmp before using cmp.Ordered"))
                }
                _ => return Err(f.at.error("E102", "unsupported generic constraint")),
            };
            for &name in types {
                let mut instance = f.clone();
                instance.name = format!("{}.{name}", f.name);
                for arg in &mut instance.args {
                    arg.ty = Type::Named(name.into())
                }
                instance.ret = Some(Type::Named(name.into()));
                expanded.push(instance)
            }
        }
        Ok(expanded)
    }
}
