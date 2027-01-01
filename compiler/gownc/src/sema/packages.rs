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
            Statement::Unsafe(body)
            | Statement::For(_, _, _, body)
            | Statement::Range(_, _, body) => specialize_locals(body, param, concrete),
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
                if path == "io/ioutil" {
                    self.nop_signatures();
                    self.discard_signatures();
                }
                continue;
            }
            self.packages.insert(local, package.to_owned());
            let codec = match path.as_str() {
                "encoding/ascii85" => Some(crate::Codec::Ascii85),
                "encoding/base32" => Some(crate::Codec::Base32),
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
                "iter" => include_str!("../../../../src/iter/iter.gown"),
                "log" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "log requires the std profile"));
                    }
                    self.logger_signatures();
                    concat!(
                        include_str!("../../../../src/log/log.gown"),
                        "\n",
                        include_str!("../../../../src/log/default.gown")
                    )
                }
                "cmp" if self.options.profile != Profile::Core => concat!(
                    include_str!("../../../../src/cmp/cmp.gown"),
                    "\n",
                    include_str!("../../../../src/cmp/or.gown")
                ),
                "cmp" => include_str!("../../../../src/cmp/cmp.gown"),
                "unicode" => concat!(
                    include_str!("../../../../src/unicode/letter.gown"),
                    "\n",
                    include_str!("../../../../src/unicode/casetables.gown"),
                    "\n",
                    include_str!("../../../../src/unicode/graphic.gown")
                ),
                "unicode/utf8" => concat!(
                    include_str!("../../../../src/unicode/utf8/utf8.gown"),
                    "\n",
                    include_str!("../../../../src/internal/text-rune.gown")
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
                        include_str!("../../../../src/time/time.gown"),
                        "\n",
                        include_str!("../../../../src/time/calendar.gown"),
                        "\n",
                        include_str!("../../../../src/time/zone.gown"),
                        "\n",
                        include_str!("../../../../src/time/layout.gown"),
                        "\n",
                        include_str!("../../../../src/time/parse.gown"),
                        "\n",
                        include_str!("../../../../src/time/format.gown")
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
                        include_str!("../../../../src/net/http/http.gown"),
                        "\n",
                        include_str!("../../../../src/net/http/status.gown"),
                        "\n",
                        include_str!("../../../../src/net/http/redirect.gown"),
                        "\n",
                        include_str!("../../../../src/net/http/sniff.gown"),
                        "\n",
                        include_str!("../../../../src/internal/unhex.gown")
                    )
                }
                "bufio" => {
                    self.scanner_signatures();
                    self.buffered_reader_signatures();
                    self.buffered_writer_signatures();
                    concat!(
                        include_str!("../../../../src/bufio/scan.gown"),
                        "\n",
                        include_str!("../../../../src/bufio/split.gown"),
                        "\n",
                        include_str!("../../../../src/bufio/stream.gown"),
                        "\n",
                        include_str!("../../../../src/bufio/reader.gown"),
                        "\n",
                        include_str!("../../../../src/bufio/writer.gown"),
                        "\n",
                        include_str!("../../../../src/internal/space.gown"),
                        "\n",
                        include_str!("../../../../src/internal/utf8.gown")
                    )
                }
                "io" => {
                    self.require_alloc(at)?;
                    self.io_signatures();
                    concat!(
                        include_str!("../../../../src/io/copy.gown"),
                        "\n",
                        include_str!("../../../../src/io/offset.gown"),
                        "\n",
                        include_str!("../../../../src/io/discard.gown")
                    )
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
                    concat!(
                        include_str!("../../../../src/os/file.gown"),
                        "\n",
                        include_str!("../../../../src/os/env.gown"),
                        "\n",
                        include_str!("../../../../src/internal/utf8.gown")
                    )
                }
                "path/filepath" => concat!(
                    include_str!("../../../../src/path/filepath/path.gown"),
                    "\n",
                    include_str!("../../../../src/path/filepath/local.gown"),
                    "\n",
                    include_str!("../../../../src/internal/fs-path.gown"),
                    "\n",
                    include_str!("../../../../src/path/join.gown"),
                    "\n",
                    include_str!("../../../../src/path/match.gown"),
                    "\n",
                    include_str!("../../../../src/internal/text-rune.gown")
                ),
                "encoding/asn1" => include_str!("../../../../src/encoding/asn1/asn1.gown"),
                "encoding/pem" => concat!(
                    include_str!("../../../../src/encoding/pem/pem.gown"),
                    "\n",
                    include_str!("../../../../src/internal/utf8.gown"),
                    "\n",
                    include_str!("../../../../src/internal/space.gown")
                ),
                "path" => concat!(
                    include_str!("../../../../src/path/path.gown"),
                    "\n",
                    include_str!("../../../../src/path/join.gown"),
                    "\n",
                    include_str!("../../../../src/path/match.gown"),
                    "\n",
                    include_str!("../../../../src/internal/text-rune.gown")
                ),
                "html" => include_str!("../../../../src/html/escape.gown"),
                "mime" => concat!(
                    include_str!("../../../../src/mime/mediatype.gown"),
                    "\n",
                    include_str!("../../../../src/internal/mime-token.gown"),
                    "\n",
                    include_str!("../../../../src/mime/type.gown"),
                    "\n",
                    include_str!("../../../../src/mime/continuation.gown"),
                    "\n",
                    include_str!("../../../../src/internal/unhex.gown"),
                    "\n",
                    include_str!("../../../../src/internal/space.gown"),
                    "\n",
                    include_str!("../../../../src/internal/utf8.gown")
                ),
                "net/url" => concat!(
                    include_str!("../../../../src/net/url/url.gown"),
                    "\n",
                    include_str!("../../../../src/internal/unhex.gown"),
                    "\n",
                    include_str!("../../../../src/internal/utf8.gown")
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
                    if self.options.profile == Profile::Std {
                        concat!(
                            include_str!("../../../../src/fmt/format.gown"),
                            "\n",
                            include_str!("../../../../src/fmt/print.gown")
                        )
                    } else {
                        include_str!("../../../../src/fmt/format.gown")
                    }
                }
                "errors" => {
                    self.functions.insert(
                        "errors.Unwrap".into(),
                        Signature {
                            args: vec![(Mode::Value, Ty::Error)],
                            ret: vec![Ty::Error],
                        },
                    );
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
                    self.codec_streams(crate::Codec::Ascii85);
                    concat!(
                        include_str!("../../../../src/encoding/ascii85/ascii85.gown"),
                        "\n",
                        include_str!("../../../../src/encoding/ascii85/stream.gown")
                    )
                }
                "encoding/hex" => {
                    self.hex_signatures();
                    concat!(
                        include_str!("../../../../src/encoding/hex/hex.gown"),
                        "\n",
                        include_str!("../../../../src/encoding/hex/dump.gown"),
                        "\n",
                        include_str!("../../../../src/encoding/hex/stream.gown"),
                        "\n",
                        include_str!("../../../../src/internal/unhex.gown")
                    )
                }
                "encoding/base32" => {
                    self.codec_streams(crate::Codec::Base32);
                    concat!(
                        include_str!("../../../../src/encoding/base32/base32.gown"),
                        "\n",
                        include_str!("../../../../src/internal/block-encoder.gown"),
                        "\n",
                        include_str!("../../../../src/internal/block-reader.gown"),
                        "\n",
                        include_str!("../../../../src/encoding/base32/stream.gown")
                    )
                }
                "encoding/base64" => {
                    self.codec_streams(crate::Codec::Base64);
                    concat!(
                        include_str!("../../../../src/encoding/base64/base64.gown"),
                        "\n",
                        include_str!("../../../../src/internal/block-encoder.gown"),
                        "\n",
                        include_str!("../../../../src/internal/block-reader.gown"),
                        "\n",
                        include_str!("../../../../src/encoding/base64/stream.gown")
                    )
                }
                "encoding/binary" => concat!(
                    include_str!("../../../../src/encoding/binary/binary.gown"),
                    "\n",
                    include_str!("../../../../src/encoding/binary/varint.gown")
                ),
                "encoding/json" => concat!(
                    include_str!("../../../../src/encoding/json/json.gown"),
                    "\n",
                    include_str!("../../../../src/encoding/json/object.gown"),
                    "\n",
                    include_str!("../../../../src/encoding/json/encode.gown"),
                    "\n",
                    include_str!("../../../../src/internal/utf8.gown")
                ),
                "bytes" => {
                    self.cursor_signatures("bytes", Ty::BytesReader, Ty::Buffer(Element::Byte));
                    self.byte_buffer_signatures();
                    concat!(
                        include_str!("../../../../src/bytes/bytes.gown"),
                        "\n",
                        include_str!("../../../../src/internal/reader.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/buffer.gown"),
                        "\n",
                        include_str!("../../../../src/internal/utf8.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/case.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/replace.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/search.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/split.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/iter.gown"),
                        "\n",
                        include_str!("../../../../src/bytes/cut.gown"),
                        "\n",
                        include_str!("../../../../src/internal/size.gown"),
                        "\n",
                        include_str!("../../../../src/internal/word.gown"),
                        "\n",
                        include_str!("../../../../src/internal/fold.gown"),
                        "\n",
                        include_str!("../../../../src/internal/space.gown")
                    )
                }
                "strings" => {
                    self.cursor_signatures("strings", Ty::StringReader, Ty::String);
                    concat!(
                        include_str!("../../../../src/strings/strings.gown"),
                        "\n",
                        include_str!("../../../../src/internal/reader.gown"),
                        "\n",
                        include_str!("../../../../src/strings/split.gown"),
                        "\n",
                        include_str!("../../../../src/strings/case.gown"),
                        "\n",
                        include_str!("../../../../src/strings/replace.gown"),
                        "\n",
                        include_str!("../../../../src/internal/size.gown"),
                        "\n",
                        include_str!("../../../../src/internal/word.gown"),
                        "\n",
                        include_str!("../../../../src/internal/fold.gown"),
                        "\n",
                        include_str!("../../../../src/strings/search.gown"),
                        "\n",
                        include_str!("../../../../src/strings/iter.gown"),
                        "\n",
                        include_str!("../../../../src/strings/cut.gown"),
                        "\n",
                        include_str!("../../../../src/internal/space.gown")
                    )
                }
                "strconv" if self.options.profile == Profile::Std => concat!(
                    include_str!("../../../../src/strconv/strconv.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/parse.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/quote.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/float.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/uscale.gown")
                ),
                "strconv" => concat!(
                    include_str!("../../../../src/strconv/strconv.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/parse.gown"),
                    "\n",
                    include_str!("../../../../src/strconv/quote.gown")
                ),
                "slices" => concat!(
                    include_str!("../../../../src/slices/slices.gown"),
                    "\n",
                    include_str!("../../../../src/slices/edit.gown"),
                    "\n",
                    include_str!("../../../../src/slices/iter.gown")
                ),
                "math" => include_str!("../../../../src/math/math.gown"),
                "math/bits" => include_str!("../../../../src/math/bits/bits.gown"),
                _ => return Err(at.error("E101", format!("unknown package '{path}'"))),
            };
            if !matches!(package, "cmp" | "unicode" | "math" | "bits") {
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
            if matches!(package, "filepath" | "os") {
                let (separator, list) = if cfg!(windows) { (92, 59) } else { (47, 58) };
                let names = if package == "os" {
                    ["PathSeparator", "PathListSeparator"]
                } else {
                    ["Separator", "ListSeparator"]
                };
                for (name, value) in names.into_iter().zip([separator, list]) {
                    let constant = constants::Constant {
                        value,
                        ty: Ty::INT,
                        at,
                    };
                    package_scope.constants.insert(name.into(), constant);
                    self.constants.insert(format!("{package}.{name}"), constant);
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
                "base32" | "base64" | "bufio" | "bytes" | "hex" | "fmt" | "os" | "pem" | "time" => {
                    &[("decodedText", BYTES)]
                }
                "html" | "url" | "mime" | "strconv" | "strings" => {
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
            if matches!(package, "path" | "filepath" | "strconv" | "bufio") {
                package_scope
                    .packages
                    .insert(package.into(), package.into());
            }
            if package == "os" {
                package_scope.packages.insert("os".into(), "os".into());
                package_scope.constants.insert(
                    "appleHost".into(),
                    constants::Constant {
                        value: if cfg!(target_os = "macos") { 1 } else { 0 },
                        ty: Ty::INT,
                        at,
                    },
                );
                package_scope.register("rawEnv", &[(Mode::Shared, Ty::String)], &[BYTES, Ty::Bool]);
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
            if package == "fmt" && self.options.profile == Profile::Std {
                package_scope.register("writeStdout", &[(Mode::Shared, BYTES)], &[Ty::INT]);
            }
            if package == "filepath" {
                package_scope.register("dosDevice", &[(Mode::Shared, BYTES)], &[Ty::INT]);
            }
            if package == "log" {
                package_scope.register("standardError", &[(Mode::Shared, BYTES)], &[Ty::INT]);
                package_scope.register("defaultFlags", &[], &[Ty::INT]);
                package_scope.register("setDefaultFlags", &[(Mode::Value, Ty::INT)], &[]);
                package_scope.register("defaultPrefix", &[], &[Ty::String]);
            }
            if package == "slices" || package == "cmp" {
                // Exchange moves text out of a slice in the sorter and cmp.Or.
                package_scope
                    .packages
                    .insert("slices".into(), "slices".into());
            }
            if package == "slices" {
                let ints = Ty::Buffer(Element::Int);
                package_scope.register(
                    "finishInts",
                    &[
                        (Mode::Value, ints),
                        (Mode::Value, Ty::INT),
                        (Mode::Value, Ty::Bool),
                    ],
                    &[ints],
                );
                package_scope.register("checkSlice", &[(Mode::Value, Ty::Bool)], &[]);
            }
            if package == "math" {
                for (width, fp, word) in [
                    (32, Ty::Float(Float::F32), Integer::Uint32.ty()),
                    (64, Ty::Float(Float::F64), Integer::Uint64.ty()),
                ] {
                    package_scope.register(
                        &format!("toBits{width}"),
                        &[(Mode::Value, fp)],
                        &[word],
                    );
                    package_scope.register(
                        &format!("fromBits{width}"),
                        &[(Mode::Value, word)],
                        &[fp],
                    );
                }
            }
            if path == "math/bits" {
                package_scope.register(
                    "checkDivisor",
                    &[(Mode::Value, Integer::Uint64.ty()); 2],
                    &[],
                );
            }
            let mut functions = lower_module(module, &mut package_scope)?;
            if matches!(
                path.as_str(),
                "net/http"
                    | "bufio"
                    | "io"
                    | "log"
                    | "bytes"
                    | "unicode"
                    | "unicode/utf8"
                    | "math"
                    | "math/bits"
                    | "encoding/binary"
            ) {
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
                    ("io", "discardWrite") => "internal.discard.Write".into(),
                    ("io", "discardWriteString") => "internal.discard.WriteString".into(),
                    ("io", "discardReadFrom") => "internal.discard.ReadFrom".into(),
                    ("json", "unmarshalWord") => json::WORD.into(),
                    ("unicode", name) => match name.split_once("CaseTo") {
                        Some((locale @ ("Turkish" | "Azeri"), method)) => {
                            format!("unicode.{locale}Case.To{method}")
                        }
                        _ => format!("unicode.{name}"),
                    },
                    ("hex", "invalidByteMessage") => "hex.InvalidByteError.Error".into(),
                    ("time", name) => match name.strip_prefix("Time") {
                        Some(method) => format!("time.Time.{method}"),
                        None => format!("time.{name}"),
                    },
                    ("base32" | "base64", name) => match name.split_once("Encoding") {
                        Some((
                            alphabet @ ("Std" | "URL" | "Hex" | "RawStd" | "RawURL"),
                            method,
                        )) => {
                            format!("{package}.{alphabet}Encoding.{method}")
                        }
                        _ => format!("{package}.{name}"),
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
                symbols.insert("rawEnv".into(), "internal.rawEnv".into());
            }
            if package == "fmt" {
                symbols.insert("writeStdout".into(), "internal.writeStdout".into());
            }
            if package == "filepath" {
                symbols.insert("dosDevice".into(), "internal.dosDevice".into());
            }
            if package == "log" {
                for name in [
                    "standardError",
                    "defaultFlags",
                    "setDefaultFlags",
                    "defaultPrefix",
                ] {
                    symbols.insert(name.into(), format!("internal.{name}"));
                }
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
            if package == "math" {
                for width in [32, 64] {
                    for prefix in ["toBits", "fromBits"] {
                        symbols.insert(format!("{prefix}{width}"), format!("internal.bits{width}"));
                    }
                }
            }
            if path == "math/bits" {
                symbols.insert("checkDivisor".into(), "internal.checkDivisor".into());
            }
            if package == "slices" {
                for name in ["finishInts", "checkSlice"] {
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
            if f.linkage != Linkage::Internal {
                return Err(f
                    .at
                    .error("E102", "C functions cannot declare type parameters"));
            }
            // Go 1.27.5 types2/call.go resolves the selector before inferring
            // method arguments. Keep each receiver's domain separate, even
            // when two methods and a free function share the same spelling.
            let symbol = if let Some(recv) = &f.receiver {
                let ty = self.resolve(&recv.ty, recv.at)?;
                if !matches!(ty.record_id(), Some(id) if id >= self.record_base) {
                    return Err(recv
                        .at
                        .error("E102", "a generic method requires a local concrete record"));
                }
                if self.field(ty, &f.name, f.at).is_ok() {
                    return Err(f.at.error("E101", "method conflicts with a field"));
                }
                self.method(ty, &f.name, f.at)?
            } else {
                f.name.clone()
            };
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
                let mut prefix = f.args[..i]
                    .iter()
                    .map(|p| match &p.ty {
                        Type::Callback(sig) if sig.uses(&param) => Ok(None),
                        _ => self.parameter(p).map(Some),
                    })
                    .collect::<Result<Vec<_>>>()?;
                if let Some(receiver) = &f.receiver {
                    prefix.insert(0, Some(self.parameter(receiver)?));
                }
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
                        matches!(&arg.ty, Type::Callback(sig) if sig.uses(&param))
                            .then_some(i + usize::from(f.receiver.is_some()))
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

            if symbol == "main"
                || builtin(&symbol)
                || self.types.contains_key(&symbol)
                || self.constants.contains_key(&symbol)
                || self.packages.contains_key(&symbol)
                || self.generics.contains_key(&symbol)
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
                symbol,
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
