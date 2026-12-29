//! Resolve bundled packages and materialize scalar generic instances before typing bodies.
use super::*;
use crate::frontend::Function as Decl;

impl Table {
    pub(super) fn import(
        &mut self,
        imports: Vec<(String, Span)>,
        records: bool,
    ) -> Result<Vec<Function>> {
        let mut result = vec![];
        for (path, at) in imports {
            let package = path.rsplit('/').next().unwrap();
            if !self.packages.insert(package.to_owned()) {
                return Err(at.error("E101", "duplicate package import"));
            }
            let objects = records && path == "encoding/json";
            let source = match path.as_str() {
                "cmp" => continue,
                "database/sql" | "context" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", format!("{path} requires the std profile")));
                    }
                    if package == "context" {
                        self.types.insert("context.Context".into(), Ty::Context);
                        self.functions.insert(
                            "context.Background".into(),
                            Signature {
                                args: vec![],
                                ret: vec![Ty::Context],
                            },
                        );
                    } else {
                        self.sql_signatures();
                    }
                    continue;
                }
                "net/http" | "net/http/httptest" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", format!("{path} requires the std profile")));
                    }
                    if path == "net/http/httptest" {
                        continue;
                    }
                    self.http_signatures();
                    include_str!("../../../../library/net/http/http.gown")
                }
                "bufio" => {
                    self.scanner_signatures();
                    concat!(
                        include_str!("../../../../library/bufio/scan.gown"),
                        "\n",
                        include_str!("../../../../library/internal/utf8.gown")
                    )
                }
                "io" => {
                    self.require_alloc(at)?;
                    self.io_signatures();
                    continue;
                }
                "os" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "os requires the std profile"));
                    }
                    if !cfg!(any(target_os = "macos", target_os = "linux")) {
                        return Err(at.error(
                            "E302",
                            "os.ReadFile currently supports macOS and Linux hosts",
                        ));
                    }
                    self.file_signatures();
                    self.functions.insert(
                        "os.ReadFile".into(),
                        Signature {
                            args: vec![(Mode::Shared, Ty::String)],
                            ret: vec![Ty::Buffer(Element::Byte), Ty::Error],
                        },
                    );
                    continue;
                }
                "fmt" => {
                    self.functions.insert(
                        "fmt.Errorf".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::TextLiteral), (Mode::Value, Ty::Error)],
                            ret: vec![Ty::Error],
                        },
                    );
                    continue;
                }
                "errors" => {
                    self.functions.insert(
                        "errors.Is".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::Error); 2],
                            ret: vec![Ty::Bool],
                        },
                    );
                    self.functions.insert(
                        "errors.New".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::TextLiteral)],
                            ret: vec![Ty::Error],
                        },
                    );
                    continue;
                }
                "encoding/json" if objects => concat!(
                    include_str!("../../../../library/encoding/json/json.gown"),
                    "\n",
                    include_str!("../../../../library/encoding/json/object.gown"),
                    "\n",
                    include_str!("../../../../library/internal/utf8.gown")
                ),
                "encoding/json" => include_str!("../../../../library/encoding/json/json.gown"),
                "bytes" => {
                    self.types.insert("bytes.Buffer".into(), Ty::ByteBuffer);
                    // Package metadata, including the receiver permissions,
                    // goes through the ordinary argument and result checker.
                    for (name, mode, ret) in [
                        ("Bytes", Mode::Shared, vec![Ty::View(Element::Byte)]),
                        ("Reset", Mode::Unique, vec![]),
                        ("WriteString", Mode::Unique, vec![]),
                    ] {
                        let mut args = vec![(mode, Ty::ByteBuffer)];
                        if name == "WriteString" {
                            args.push((Mode::Value, Ty::TextLiteral))
                        }
                        self.functions
                            .insert(format!("bytes.Buffer.{name}"), Signature { args, ret });
                    }
                    include_str!("../../../../library/bytes/bytes.gown")
                }
                "slices" => include_str!("../../../../library/slices/slices.gown"),
                _ => return Err(at.error("E101", format!("unknown package '{path}'"))),
            };
            self.require_alloc(at)?;
            // Package bodies have their own scope. Only their public signatures
            // participate in argument lowering in the importing file.
            let module = frontend::parse(source, true)?;
            let mut package_scope = Table {
                options: Options {
                    library: true,
                    ..self.options
                },
                ..Table::default()
            };
            if objects {
                // Only the bundled decoder can copy already validated UTF-8.
                package_scope.functions.insert(
                    "decodedText".into(),
                    Signature {
                        args: vec![(Mode::Shared, Ty::Buffer(Element::Byte))],
                        ret: vec![Ty::String],
                    },
                );
            }
            let mut functions = lower_module(module, package_scope)?;
            for f in &mut functions {
                let public = f.name.starts_with(|c: char| c.is_ascii_uppercase());
                f.name = format!("{package}.{}", f.name);
                for inst in &mut f.code {
                    if let Action::Call(_, name, _) = &mut inst.op {
                        if objects && name == "decodedText" {
                            *name = "internal.decodedText".into();
                        } else if !name.contains('.') {
                            *name = format!("{package}.{name}");
                        }
                    }
                }
                if public {
                    let args = f.locals[..f.params]
                        .iter()
                        .map(|p| (p.mode, p.ty))
                        .collect();
                    self.functions.insert(
                        f.name.clone(),
                        Signature {
                            args,
                            ret: f.ret.clone(),
                        },
                    );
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
            if f.borrowed
                || f.linkage != Linkage::Internal
                || f.receiver.is_some()
                || f.args.is_empty()
                || !(f.ret.is_empty()
                    || matches!(f.ret.as_slice(),[Type::Named(name)] if name==&param || name=="bool"))
                || f.args
                    .iter()
                    .any(|p| !matches!(&p.ty,Type::Named(name) if name==&param))
            {
                return Err(f.at.error(
                    "E102",
                    "generic parameters must use T, &T or &mut T and the result must be T, bool or absent",
                ));
            }
            if f.name == "main"
                || builtin(&f.name)
                || self.types.contains_key(&f.name)
                || self.packages.contains(&f.name)
                || self
                    .generics
                    .insert(f.name.clone(), f.args[0].mode)
                    .is_some()
            {
                return Err(f
                    .at
                    .error("E101", "duplicate or reserved generic function name"));
            }
            let types: &[&str] = match constraint.as_str() {
                "any" | "comparable" => &["int", "uint32", "bool"],
                "cmp.Ordered" if self.packages.contains("cmp") => &["int", "uint32"],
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
                if matches!(f.ret.as_slice(), [Type::Named(t)] if t == &param) {
                    instance.ret = vec![Type::Named(name.into())];
                }
                expanded.push(instance)
            }
        }
        Ok(expanded)
    }
}
