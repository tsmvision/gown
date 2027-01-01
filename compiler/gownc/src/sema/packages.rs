//! Resolve bundled packages and materialize scalar generic instances before typing bodies.
use super::*;
use crate::frontend::Function as Decl;

fn scalar_type(ty: &Type, param: &str) -> bool {
    matches!(ty, Type::Named(name) if name == param || matches!(name.as_str(), "int" | "int64" | "uint32" | "bool"))
}

fn specialize_type(ty: &mut Type, param: &str, concrete: &str) {
    match ty {
        Type::Named(name) if name == param => concrete.clone_into(name),
        Type::Callback(sig) => sig.specialize(param, concrete),
        Type::Channel(_, message) => specialize_type(message, param, concrete),
        _ => {}
    }
}

// Only block statements can introduce typed locals. If and for headers use
// simple statements, and function literals have independent declarations.
fn specialize_locals(block: &mut [Stmt], param: &str, concrete: &str) {
    for stmt in block {
        match &mut stmt.kind {
            Statement::Var(_, ty, _) => specialize_type(ty, param, concrete),
            Statement::If(_, _, yes, no) => {
                specialize_locals(yes, param, concrete);
                specialize_locals(no, param, concrete);
            }
            Statement::Select(cases) => {
                for case in cases {
                    specialize_locals(&mut case.body, param, concrete);
                }
            }
            Statement::Switch(_, _, cases) => {
                for case in cases {
                    specialize_locals(&mut case.body, param, concrete);
                }
            }
            Statement::For(_, _, _, body) | Statement::Range(_, _, body) => {
                specialize_locals(body, param, concrete)
            }
            _ => {}
        }
    }
}

impl Table {
    pub(super) fn package(&self, name: &str) -> Option<&str> {
        self.packages.get(name).map(String::as_str)
    }

    // Normalize qualified types and constraints only at lookup. Aliases never
    // change the ABI, generated symbols or permission checks.
    pub(super) fn qualified<'a>(
        &self,
        name: &'a str,
        at: Span,
    ) -> Result<std::borrow::Cow<'a, str>> {
        let Some((local, member)) = name.split_once('.') else { return Ok(name.into()) };
        let package = self
            .package(local)
            .ok_or_else(|| at.error("E101", format!("unknown package qualifier '{local}'")))?;
        if package == local {
            return Ok(name.into());
        }
        Ok(format!("{package}.{member}").into())
    }

    pub(super) fn import(
        &mut self,
        imports: Vec<frontend::Import>,
        _records: bool,
    ) -> Result<Vec<Function>> {
        let mut result = vec![];
        let mut paths = HashMap::new();
        let mut bindings = HashMap::new();
        for frontend::Import { path, alias, at } in imports {
            let package = path.rsplit('/').next().unwrap();
            let local = alias.unwrap_or_else(|| package.to_owned());
            if builtin(&local) || local == "main" {
                return Err(at.error("E101", format!("reserved package name '{local}'")));
            }
            if let Some(first) = paths.insert(path.clone(), at) {
                return Err(at
                    .error("E101", format!("duplicate import of '{path}'"))
                    .note(first, "first imported here"));
            }
            if let Some(first) = bindings.insert(local.clone(), at) {
                return Err(at
                    .error("E101", format!("duplicate package name '{local}'"))
                    .note(first, "first declared here")
                    .help("use a distinct import alias"));
            }
            if let Some(symbol) = self.local_imports.get(&path) {
                self.packages.insert(local, symbol.clone());
                continue;
            }
            self.packages.insert(local, package.to_owned());
            let codec = match path.as_str() {
                "encoding/ascii85" => Some(crate::Codec::Ascii85),
                "encoding/base64" => Some(crate::Codec::Base64),
                "encoding/hex" => Some(crate::Codec::Hex),
                _ => None,
            };
            if let Some(codec) = codec {
                self.types
                    .insert(codec.error_name().into(), Ty::CorruptInput(codec));
            }
            let objects = path == "encoding/json";
            if objects {
                self.types
                    .insert("json.DecodeError".into(), Ty::DecodeError);
                for (suffix, ty) in [("Path", Ty::String), ("Kind", Ty::INT)] {
                    self.functions.insert(
                        format!("json.DecodeError.{suffix}"),
                        Signature {
                            args: vec![(Mode::Shared, Ty::DecodeError)],
                            ret: vec![ty],
                        },
                    );
                }
            }
            let source = match path.as_str() {
                "cmp" => include_str!("../../../../library/cmp/cmp.gown"),
                "unicode" => concat!(
                    include_str!("../../../../library/unicode/letter.gown"),
                    "\n",
                    include_str!("../../../../library/unicode/graphic.gown")
                ),
                "unicode/utf8" => concat!(
                    include_str!("../../../../library/unicode/utf8/utf8.gown"),
                    "\n",
                    include_str!("../../../../library/internal/text-rune.gown")
                ),
                "reflect" => {
                    self.require_alloc(at)?;
                    self.types.insert("reflect.Type".into(), Ty::ReflectType);
                    continue;
                }
                "maps" => {
                    self.require_alloc(at)?;
                    self.map_signatures();
                    continue;
                }
                "time" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "time requires the std profile"));
                    }
                    self.time_signatures(at);
                    concat!(
                        include_str!("../../../../library/time/time.gown"),
                        "\n",
                        include_str!("../../../../library/time/calendar.gown"),
                        "\n",
                        include_str!("../../../../library/time/zone.gown"),
                        "\n",
                        include_str!("../../../../library/time/layout.gown"),
                        "\n",
                        include_str!("../../../../library/time/parse.gown"),
                        "\n",
                        include_str!("../../../../library/time/format.gown")
                    )
                }
                "database/sql" | "context" | "sync" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", format!("{path} requires the std profile")));
                    }
                    match package {
                        "context" => self.context_signatures(),
                        "sync" => self.sync_signatures(),
                        _ => self.sql_signatures(),
                    }
                    continue;
                }
                "net" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "net requires the std profile"));
                    }
                    self.net_signatures();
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
                    concat!(
                        include_str!("../../../../library/net/http/http.gown"),
                        "\n",
                        include_str!("../../../../library/net/http/status.gown"),
                        "\n",
                        include_str!("../../../../library/net/http/redirect.gown"),
                        "\n",
                        include_str!("../../../../library/net/http/sniff.gown"),
                        "\n",
                        include_str!("../../../../library/internal/unhex.gown")
                    )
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
                    include_str!("../../../../library/io/copy.gown")
                }
                "os" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "os requires the std profile"));
                    }
                    if !cfg!(any(
                        target_os = "macos",
                        target_os = "linux",
                        target_os = "windows"
                    )) {
                        return Err(at.error(
                            "E302",
                            "os.ReadFile supports Windows, Linux and macOS hosts",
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
                    include_str!("../../../../library/os/file.gown")
                }
                "path/filepath" => concat!(
                    include_str!("../../../../library/path/filepath/path.gown"),
                    "\n",
                    include_str!("../../../../library/path/join.gown"),
                    "\n",
                    include_str!("../../../../library/path/match.gown"),
                    "\n",
                    include_str!("../../../../library/internal/text-rune.gown")
                ),
                "encoding/asn1" => include_str!("../../../../library/encoding/asn1/asn1.gown"),
                "encoding/pem" => concat!(
                    include_str!("../../../../library/encoding/pem/pem.gown"),
                    "\n",
                    include_str!("../../../../library/internal/utf8.gown"),
                    "\n",
                    include_str!("../../../../library/internal/space.gown")
                ),
                "path" => concat!(
                    include_str!("../../../../library/path/path.gown"),
                    "\n",
                    include_str!("../../../../library/path/join.gown"),
                    "\n",
                    include_str!("../../../../library/path/match.gown"),
                    "\n",
                    include_str!("../../../../library/internal/text-rune.gown")
                ),
                "html" => include_str!("../../../../library/html/escape.gown"),
                "mime" => concat!(
                    include_str!("../../../../library/mime/mediatype.gown"),
                    "\n",
                    include_str!("../../../../library/mime/type.gown"),
                    "\n",
                    include_str!("../../../../library/mime/continuation.gown"),
                    "\n",
                    include_str!("../../../../library/internal/unhex.gown"),
                    "\n",
                    include_str!("../../../../library/internal/space.gown"),
                    "\n",
                    include_str!("../../../../library/internal/utf8.gown")
                ),
                "net/url" => concat!(
                    include_str!("../../../../library/net/url/url.gown"),
                    "\n",
                    include_str!("../../../../library/internal/unhex.gown"),
                    "\n",
                    include_str!("../../../../library/internal/utf8.gown")
                ),
                "fmt" => {
                    self.functions.insert(
                        "fmt.Errorf".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::TextLiteral), (Mode::Value, Ty::Error)],
                            ret: vec![Ty::Error],
                        },
                    );
                    if self.options.profile == Profile::Core {
                        continue;
                    }
                    include_str!("../../../../library/fmt/format.gown")
                }
                "errors" => {
                    self.functions.insert(
                        "errors.As".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::Error), (Mode::Unique, Ty::DecodeError)],
                            ret: vec![Ty::Bool],
                        },
                    );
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
                "encoding/ascii85" => {
                    include_str!("../../../../library/encoding/ascii85/ascii85.gown")
                }
                "encoding/hex" => {
                    self.hex_signatures();
                    concat!(
                        include_str!("../../../../library/encoding/hex/hex.gown"),
                        "\n",
                        include_str!("../../../../library/encoding/hex/dump.gown"),
                        "\n",
                        include_str!("../../../../library/internal/unhex.gown")
                    )
                }
                "encoding/base64" => {
                    include_str!("../../../../library/encoding/base64/base64.gown")
                }
                "encoding/binary" => {
                    include_str!("../../../../library/encoding/binary/binary.gown")
                }
                "encoding/json" => concat!(
                    include_str!("../../../../library/encoding/json/json.gown"),
                    "\n",
                    include_str!("../../../../library/encoding/json/object.gown"),
                    "\n",
                    include_str!("../../../../library/encoding/json/encode.gown"),
                    "\n",
                    include_str!("../../../../library/internal/utf8.gown")
                ),
                "bytes" => {
                    self.types.insert("bytes.Buffer".into(), Ty::ByteBuffer);
                    // Package metadata, including the receiver permissions,
                    // goes through the ordinary argument and result checker.
                    let shared = (Mode::Shared, Ty::ByteBuffer);
                    let write = (Mode::Unique, Ty::ByteBuffer);
                    let integer = (Mode::Value, Ty::INT);
                    self.register(
                        "bytes.Buffer.Bytes",
                        &[shared],
                        &[Ty::View(ViewKind::Buffer(Element::Byte))],
                    );
                    self.register(
                        "bytes.NewBuffer",
                        &[(Mode::Value, Ty::Buffer(Element::Byte))],
                        &[Ty::ByteBuffer],
                    );
                    self.register(
                        "bytes.NewBufferString",
                        &[(Mode::Shared, Ty::String)],
                        &[Ty::ByteBuffer],
                    );
                    self.register("bytes.Buffer.Len", &[shared], &[Ty::INT]);
                    self.register(
                        "bytes.Buffer.Next",
                        &[write, integer],
                        &[Ty::View(ViewKind::Buffer(Element::Byte))],
                    );
                    self.functions.insert(
                        "bytes.Buffer.Read".into(),
                        resources::read_signature(Ty::ByteBuffer),
                    );
                    self.register("bytes.Buffer.ReadByte", &[write], &[Ty::INT, Ty::Error]);
                    self.register("bytes.Buffer.UnreadByte", &[write], &[Ty::Error]);
                    self.register("bytes.Buffer.Reset", &[write], &[]);
                    self.register("bytes.Buffer.Truncate", &[write, integer], &[]);
                    self.register("bytes.Buffer.WriteByte", &[write, integer], &[Ty::Error]);
                    self.functions.insert(
                        "bytes.Buffer.Write".into(),
                        resources::write_signature(Ty::ByteBuffer),
                    );
                    self.register(
                        "bytes.Buffer.WriteString",
                        &[write, (Mode::Shared, Ty::String)],
                        &[Ty::INT, Ty::Error],
                    );
                    concat!(
                        include_str!("../../../../library/bytes/bytes.gown"),
                        "\n",
                        include_str!("../../../../library/bytes/buffer.gown"),
                        "\n",
                        include_str!("../../../../library/bytes/case.gown"),
                        "\n",
                        include_str!("../../../../library/bytes/replace.gown"),
                        "\n",
                        include_str!("../../../../library/bytes/search.gown"),
                        "\n",
                        include_str!("../../../../library/bytes/split.gown"),
                        "\n",
                        include_str!("../../../../library/internal/size.gown"),
                        "\n",
                        include_str!("../../../../library/internal/word.gown"),
                        "\n",
                        include_str!("../../../../library/internal/fold.gown"),
                        "\n",
                        include_str!("../../../../library/internal/space.gown")
                    )
                }
                "strings" => concat!(
                    include_str!("../../../../library/strings/strings.gown"),
                    "\n",
                    include_str!("../../../../library/strings/split.gown"),
                    "\n",
                    include_str!("../../../../library/strings/case.gown"),
                    "\n",
                    include_str!("../../../../library/strings/replace.gown"),
                    "\n",
                    include_str!("../../../../library/internal/size.gown"),
                    "\n",
                    include_str!("../../../../library/internal/word.gown"),
                    "\n",
                    include_str!("../../../../library/internal/fold.gown"),
                    "\n",
                    include_str!("../../../../library/strings/search.gown"),
                    "\n",
                    include_str!("../../../../library/internal/space.gown")
                ),
                "strconv" if self.options.profile == Profile::Std => concat!(
                    include_str!("../../../../library/strconv/strconv.gown"),
                    "\n",
                    include_str!("../../../../library/strconv/parse.gown"),
                    "\n",
                    include_str!("../../../../library/strconv/float.gown"),
                    "\n",
                    include_str!("../../../../library/strconv/uscale.gown")
                ),
                "strconv" => concat!(
                    include_str!("../../../../library/strconv/strconv.gown"),
                    "\n",
                    include_str!("../../../../library/strconv/parse.gown")
                ),
                "slices" => include_str!("../../../../library/slices/slices.gown"),
                _ => return Err(at.error("E101", format!("unknown package '{path}'"))),
            };
            if !matches!(package, "cmp" | "unicode") {
                self.require_alloc(at)?;
            }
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
            if package == "unicode" {
                for reader in ["caseRange", "rangeField"] {
                    package_scope.register(reader, &[(Mode::Value, Ty::INT); 2], &[Ty::INT]);
                }
                let mut start = 0;
                for &(name, rows) in crate::unicode::TABLES {
                    let end = start + rows.len() as i64;
                    for (suffix, value) in [("Start", start), ("End", end)] {
                        package_scope.constants.insert(
                            format!("{name}{suffix}"),
                            constants::Constant {
                                value,
                                ty: Ty::INT,
                                at,
                            },
                        );
                    }
                    start = end;
                }
            }
            if package == "time" {
                let word = (Mode::Value, Ty::INT);
                package_scope.types.insert("Time".into(), Ty::Instant);
                package_scope.register("hostZone", &[word], &[Ty::INT; 7]);
                package_scope.register("compose", &[word; 6], &[Ty::Instant]);
                package_scope.register("parts", &[(Mode::Shared, Ty::Instant)], &[Ty::INT; 6]);
            }
            if package == "filepath" {
                let (separator, list) = if cfg!(windows) { (92, 59) } else { (47, 58) };
                for (name, value) in [("Separator", separator), ("ListSeparator", list)] {
                    let constant = constants::Constant {
                        value,
                        ty: Ty::INT,
                        at,
                    };
                    package_scope.constants.insert(name.into(), constant);
                    self.constants.insert(format!("filepath.{name}"), constant);
                }
            }
            // Only the corresponding decoder can create a typed input error.
            if codec == Some(crate::Codec::Hex) {
                package_scope.types.insert(
                    "InvalidByteError".into(),
                    Ty::CorruptInput(crate::Codec::Hex),
                );
            }
            if codec.is_some() {
                package_scope.functions.insert(
                    "corrupt".into(),
                    Signature {
                        args: vec![(Mode::Value, Ty::INT)],
                        ret: vec![Ty::Error],
                    },
                );
            }
            // Only trusted package bodies can turn checked bytes into strings.
            // JSON and URL decoders validate UTF-8 and NUL. The other byte
            // producers preserve UTF-8 or generate ASCII.
            // Keep each table constant so even Rust 1.68 promotes the slice
            // past the end of the match expression.
            const BYTES: Ty = Ty::Buffer(Element::Byte);
            let text_copies: &[(&str, Ty)] = match package {
                "json" => &[("decodedText", BYTES), ("copyKey", Ty::String)],
                "base64" | "hex" | "fmt" | "pem" | "time" => &[("decodedText", BYTES)],
                "html" | "url" | "mime" | "strings" => {
                    &[("decodedText", BYTES), ("cloneText", Ty::String)]
                }
                "path" | "filepath" => &[("pathText", BYTES), ("cloneText", Ty::String)],
                _ => &[],
            };
            for &(name, ty) in text_copies {
                package_scope.functions.insert(
                    name.into(),
                    Signature {
                        args: vec![(Mode::Shared, ty)],
                        ret: vec![Ty::String],
                    },
                );
            }
            if matches!(package, "path" | "filepath") {
                package_scope
                    .packages
                    .insert(package.into(), package.into());
            }
            if package == "os" {
                package_scope.packages.insert("os".into(), "os".into());
                package_scope.file_signatures();
                package_scope.functions.insert(
                    "openWrite".into(),
                    Signature {
                        args: vec![(Mode::Shared, Ty::String), (Mode::Value, Ty::INT)],
                        ret: vec![Ty::File, Ty::Error],
                    },
                );
            }
            if package == "io" {
                package_scope.packages.insert("io".into(), "io".into());
                package_scope.io_signatures();
            }
            if package == "strconv" && self.options.profile == Profile::Std {
                package_scope.decimal_primitives();
            }
            let mut functions = lower_module(module, &mut package_scope)?;
            if matches!(path.as_str(), "net/http" | "unicode" | "unicode/utf8") {
                for (name, constant) in &package_scope.constants {
                    if sources::public(name) {
                        self.constants.insert(
                            format!("{package}.{name}"),
                            constants::Constant { at, ..*constant },
                        );
                    }
                }
            }
            // Call inference and callback selection need the checked constraint
            // as well as the specialized signatures. Report it at the import.
            for (name, generic) in package_scope.generics {
                if name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    self.generics
                        .insert(format!("{package}.{name}"), Generic { at, ..generic });
                }
            }
            // The same declaration may be called directly or passed as a
            // callback. Both references must stay in the defining package.
            let mut symbols = HashMap::new();
            for f in &functions {
                let target = match (package, f.name.as_str()) {
                    ("json", "unmarshalWord") => json::WORD.into(),
                    ("hex", "invalidByteMessage") => "hex.InvalidByteError.Error".into(),
                    ("time", name) => match name.strip_prefix("Time") {
                        Some(method) => format!("time.Time.{method}"),
                        None => format!("time.{name}"),
                    },
                    ("base64", name) => match name.split_once("Encoding") {
                        Some((alphabet @ ("Std" | "URL"), method)) => {
                            format!("base64.{alphabet}Encoding.{method}")
                        }
                        _ => format!("base64.{name}"),
                    },
                    ("binary", name) => match name.split_once("Endian") {
                        Some((order @ ("Little" | "Big"), method)) => {
                            format!("binary.{order}Endian.{method}")
                        }
                        _ => format!("binary.{name}"),
                    },
                    _ => format!("{package}.{}", f.name),
                };
                symbols.insert(f.name.clone(), target);
            }
            if package == "unicode" {
                for reader in ["caseRange", "rangeField"] {
                    symbols.insert(reader.into(), format!("internal.{reader}"));
                }
            }
            if package == "time" {
                symbols.insert("compose".into(), "time.compose".into());
                symbols.insert("parts".into(), "time.parts".into());
                symbols.insert("hostZone".into(), "time.hostZone".into());
            }
            if codec.is_some() {
                symbols.insert("corrupt".into(), format!("{package}.corrupt"));
            }
            for &(name, _) in text_copies {
                symbols.insert(name.into(), "internal.decodedText".into());
            }
            if package == "os" {
                symbols.insert("openWrite".into(), "os.openWrite".into());
            }
            if package == "strconv" {
                for name in [
                    "readDecimal",
                    "printDecimal",
                    "decimalBits",
                    "mul64",
                    "decimalPower",
                    "finishDecimal",
                ] {
                    symbols.insert(name.into(), format!("internal.{name}"));
                }
            }
            let qualify = |name: &mut String| {
                if let Some(symbol) = symbols.get(name) {
                    name.clone_from(symbol);
                }
            };
            for f in &mut functions {
                let public = f.name.starts_with(|c: char| c.is_ascii_uppercase());
                let variadic = package_scope.variadic.contains(&f.name);
                qualify(&mut f.name);
                if public && variadic {
                    self.variadic.insert(f.name.clone());
                }
                for inst in &mut f.code {
                    if let Action::Call(_, name, args) = &mut inst.op {
                        qualify(name);
                        for arg in args {
                            if let Argument::Function(target) = arg {
                                qualify(target);
                            }
                        }
                    }
                }
                // Only exported definitions have a callback target in the
                // generated module. A compiler-only signature is insufficient.
                if public {
                    self.function_sites.insert(f.name.clone(), at);
                }
                if public || f.name == json::WORD || f.name == "hex.InvalidByteError.Error" {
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

    fn constraint_types(&self, terms: &[(String, Span)]) -> Result<Vec<&'static str>> {
        let mut seen = HashMap::new();
        let mut types = Vec::new();
        for (term, at) in terms {
            let name =
                match self.qualified(term, *at)?.as_ref() {
                    "any" | "comparable" if terms.len() == 1 => {
                        return Ok(vec!["int", "uint32", "bool"])
                    }
                    "cmp.Ordered" if terms.len() == 1 => return Ok(vec!["int", "uint32"]),
                    "int" | "int64" => "int",
                    "uint32" => "uint32",
                    "bool" => "bool",
                    _ => return Err(at
                        .error("E102", format!("unsupported constraint term '{term}'"))
                        .help(
                            "use a single named constraint or join int, uint32 and bool with '|'",
                        )),
                };
            if let Some(previous) = seen.insert(name, *at) {
                return Err(at
                    .error("E102", format!("duplicate type '{name}' in constraint"))
                    .note(previous, "the same type first appears here")
                    .help("list each type once. int64 and int name the same type"));
            }
            types.push(name);
        }
        Ok(types)
    }

    // The current constraint domain is finite. Check every supported
    // specialization once so even unused ill-typed bodies are diagnosed.
    pub(super) fn specialize(&mut self, decls: Vec<Decl>) -> Result<Vec<Decl>> {
        let mut expanded = vec![];
        for mut f in decls {
            let Some(frontend::TypeParameter { name: param, terms }) = f.generic.take() else {
                expanded.push(f);
                continue;
            };
            if f.borrowed || f.ret.iter().any(|ty| !scalar_type(ty, &param)) {
                return Err(f.at.error(
                    "E102",
                    format!("generic results must be {param}, int, uint32 or bool"),
                ));
            }
            if f.linkage != Linkage::Internal || f.receiver.is_some() {
                return Err(f
                    .at
                    .error("E102", "only ordinary free functions can be generic"));
            }
            if let Some(arg) = f
                .args
                .iter()
                .find(|p| !scalar_type(&p.ty, &param) && !matches!(p.ty, Type::Callback(_)))
            {
                return Err(arg.at.error(
                    "E102",
                    "generic inputs must be scalar values, scalar borrows or callbacks",
                ));
            }
            let inference = if let Some(i) = f
                .args
                .iter()
                .position(|p| matches!(&p.ty, Type::Named(n) if n == &param))
            {
                let prefix = f.args[..i]
                    .iter()
                    .map(|p| match &p.ty {
                        Type::Callback(sig) if sig.uses(&param) => Ok(None),
                        _ => self.parameter(p).map(Some),
                    })
                    .collect::<Result<Vec<_>>>()?;
                Inference::Scalar {
                    prefix,
                    mode: f.args[i].mode,
                }
            } else {
                let sites: Vec<_> = f
                    .args
                    .iter()
                    .enumerate()
                    .filter_map(|(i, arg)| {
                        matches!(&arg.ty, Type::Callback(sig) if sig.uses(&param)).then_some(i)
                    })
                    .collect();
                if sites.is_empty() {
                    return Err(f
                        .at
                        .error(
                            "E102",
                            format!("at least one input must use the type parameter '{param}'"),
                        )
                        .help(format!(
                            "use {param} in a scalar input, a borrow or a callback signature"
                        )));
                }
                Inference::Callbacks(sites)
            };

            if f.name == "main"
                || builtin(&f.name)
                || self.types.contains_key(&f.name)
                || self.constants.contains_key(&f.name)
                || self.packages.contains_key(&f.name)
                || self.generics.contains_key(&f.name)
            {
                return Err(f
                    .at
                    .error("E101", "duplicate or reserved generic function name"));
            }
            let types = self.constraint_types(&terms)?;
            for &name in &types {
                let mut instance = f.clone();
                instance.name = format!("{}.{name}", f.name);
                for arg in &mut instance.args {
                    specialize_type(&mut arg.ty, &param, name);
                    if let Type::Callback(sig) = &arg.ty {
                        sig.resolve().map_err(|d| {
                            d.note(terms[0].1, format!("while checking {}[{name}]", f.name))
                        })?;
                    }
                }
                for result in &mut instance.ret {
                    specialize_type(result, &param, name);
                }
                specialize_locals(&mut instance.body, &param, name);
                expanded.push(instance)
            }
            self.generics.insert(
                f.name,
                Generic {
                    parameter: param,
                    inference,
                    at: terms[0].1,
                    types,
                },
            );
        }
        Ok(expanded)
    }
}
