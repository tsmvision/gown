//! Resolve bundled packages and materialize scalar generic instances before typing bodies.
use super::*;
use crate::frontend::Function as Decl;
use crate::stdlib::standard_source;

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
            let package = crate::stdlib::package_name(&path);
            let local = alias.unwrap_or_else(|| package.to_owned());
            if builtin(&local) || local == "main" {
                return Err(at.error("E101", format!("reserved package name '{local}'")));
            }
            if let Some(first) = paths.insert(path.clone(), at) {
                return Err(at
                    .error("E101", format!("duplicate import of '{path}'"))
                    .note(first, "first imported here"));
            }
            // An explicit data import needs no runtime declarations. A
            // blank import must coexist with _ "embed" in the same file.
            if path == "time/tzdata" {
                if self.options.profile != Profile::Std {
                    return Err(at.error("E302", "time/tzdata requires the std profile"));
                }
                if local == "_" {
                    continue;
                }
            }
            if let Some(first) = bindings.insert(local.clone(), at) {
                return Err(at
                    .error("E101", format!("duplicate package name '{local}'"))
                    .note(first, "first declared here")
                    .help("use a distinct import alias"));
            }
            if let Some(symbol) = self.local_imports.get(&path) {
                self.packages.insert(local, symbol.clone());
                if path == "archive/zip" {
                    self.zip_signatures();
                }
                if path == "archive/tar" {
                    self.tar_signatures();
                }
                if path == "io/ioutil" {
                    self.nop_signatures();
                    self.discard_signatures();
                }
                continue;
            }
            self.packages.insert(local, package.to_owned());
            let codec = match path.as_str() {
                "compress/bzip2" => Some(crate::Codec::Bzip2),
                "compress/flate" => Some(crate::Codec::Flate),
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
                "time/tzdata" => continue,
                "iter" => standard_source!("iter/iter.gown"),
                "log" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", "log requires the std profile"));
                    }
                    self.logger_signatures();
                    standard_source!("log/log.gown", "log/default.gown",)
                }
                "cmp" if self.options.profile != Profile::Core => {
                    standard_source!("cmp/cmp.gown", "cmp/or.gown",)
                }
                "cmp" => standard_source!("cmp/cmp.gown"),
                "unicode" => standard_source!(
                    "unicode/letter.gown",
                    "unicode/casetables.gown",
                    "unicode/graphic.gown",
                ),
                "unicode/utf8" => {
                    standard_source!("unicode/utf8/utf8.gown", "internal/text-rune.gown",)
                }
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
                    standard_source!(
                        "time/time.gown",
                        "time/calendar.gown",
                        "time/units.gown",
                        "time/interval.gown",
                        "time/duration.gown",
                        "time/tick.gown",
                        "time/date.gown",
                        "time/binary.gown",
                        "time/text.gown",
                        "time/zone.gown",
                        "time/zoneinfo.gown",
                        "time/zonefile.gown",
                        "time/bounds.gown",
                        "time/tzset.gown",
                        "time/layout.gown",
                        "time/parse.gown",
                        "time/fault.gown",
                        "time/format.gown",
                    )
                }
                "database/sql" | "context" | "sync" | "sync/atomic" => {
                    if self.options.profile != Profile::Std {
                        return Err(at.error("E302", format!("{path} requires the std profile")));
                    }
                    match package {
                        "context" => self.context_signatures(),
                        "sync" => self.sync_signatures(),
                        "atomic" => self.atomic_signatures(),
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
                    standard_source!(
                        "net/http/http.gown",
                        "net/http/status.gown",
                        "net/http/redirect.gown",
                        "net/http/sniff.gown",
                        "internal/unhex.gown",
                    )
                }
                "bufio" => {
                    self.scanner_signatures();
                    self.buffered_reader_signatures();
                    self.buffered_writer_signatures();
                    standard_source!(
                        "bufio/scan.gown",
                        "bufio/split.gown",
                        "bufio/stream.gown",
                        "bufio/reader.gown",
                        "bufio/writer.gown",
                        "internal/space.gown",
                        "internal/utf8.gown",
                    )
                }
                "io" => {
                    self.require_alloc(at)?;
                    self.io_signatures();
                    standard_source!("io/copy.gown", "io/offset.gown", "io/discard.gown",)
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
                    standard_source!("os/file.gown", "os/env.gown", "internal/utf8.gown",)
                }
                "path/filepath" => standard_source!(
                    "path/filepath/path.gown",
                    "path/filepath/local.gown",
                    "internal/fs-path.gown",
                    "path/join.gown",
                    "path/match.gown",
                    "internal/text-rune.gown",
                ),
                "encoding/asn1" => standard_source!("encoding/asn1/asn1.gown"),
                "encoding/pem" => standard_source!(
                    "encoding/pem/pem.gown",
                    "internal/utf8.gown",
                    "internal/space.gown",
                ),
                "path" => standard_source!(
                    "path/path.gown",
                    "path/join.gown",
                    "path/match.gown",
                    "internal/text-rune.gown",
                ),
                "html" => standard_source!("html/escape.gown"),
                "mime" => standard_source!(
                    "mime/mediatype.gown",
                    "internal/mime-token.gown",
                    "mime/type.gown",
                    "mime/continuation.gown",
                    "internal/unhex.gown",
                    "internal/space.gown",
                    "internal/utf8.gown",
                ),
                "net/url" => standard_source!(
                    "net/url/url.gown",
                    "internal/unhex.gown",
                    "internal/utf8.gown",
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
                        standard_source!("fmt/format.gown", "fmt/print.gown",)
                    } else {
                        standard_source!("fmt/format.gown")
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
                    standard_source!(
                        "encoding/ascii85/ascii85.gown",
                        "encoding/ascii85/stream.gown",
                    )
                }
                "encoding/gob" => {
                    self.gob_signatures();
                    standard_source!("encoding/gob/encode.gown", "encoding/gob/decode.gown")
                }
                "encoding/hex" => {
                    self.hex_signatures();
                    standard_source!(
                        "encoding/hex/hex.gown",
                        "encoding/hex/dump.gown",
                        "encoding/hex/stream.gown",
                        "internal/unhex.gown",
                    )
                }
                "encoding/base32" => {
                    self.codec_streams(crate::Codec::Base32);
                    standard_source!(
                        "encoding/base32/base32.gown",
                        "internal/block-encoder.gown",
                        "internal/block-reader.gown",
                        "encoding/base32/stream.gown",
                    )
                }
                "encoding/base64" => {
                    self.codec_streams(crate::Codec::Base64);
                    standard_source!(
                        "encoding/base64/base64.gown",
                        "internal/block-encoder.gown",
                        "internal/block-reader.gown",
                        "encoding/base64/stream.gown",
                    )
                }
                "encoding/binary" => {
                    standard_source!("encoding/binary/binary.gown", "encoding/binary/varint.gown",)
                }
                "compress/bzip2" => {
                    self.register(
                        "bzip2.NewReader",
                        &[(Mode::Unique, Ty::READER)],
                        &[Ty::Bzip2Reader],
                    );
                    self.register(
                        "bzip2.reader.Read",
                        &[
                            (Mode::Unique, Ty::Bzip2Reader),
                            (Mode::Unique, Ty::Buffer(Element::Byte)),
                        ],
                        &[Ty::INT, Ty::Error],
                    );
                    self.register(
                        "bzip2.StructuralError.Error",
                        &[(Mode::Value, Ty::CorruptInput(crate::Codec::Bzip2))],
                        &[Ty::String],
                    );
                    standard_source!(
                        "compress/bzip2/bzip2.gown",
                        "compress/bzip2/bit_reader.gown",
                        "compress/bzip2/move_to_front.gown",
                        "compress/bzip2/huffman.gown",
                        "compress/bzip2/block.gown",
                        "compress/bzip2/reader.gown"
                    )
                }
                "compress/flate" => {
                    self.flate_signatures(Framing::Raw);
                    standard_source!(
                        "compress/flate/inflate.gown",
                        "compress/flate/huffman.gown",
                        "compress/flate/dict_decoder.gown",
                        "compress/flate/deflate.gown",
                        "compress/flate/huffman_code.gown",
                        "compress/flate/huffman_bit_writer.gown"
                    )
                }
                "compress/gzip" => {
                    self.flate_signatures(Framing::Gzip);
                    standard_source!(
                        "compress/gzip/gunzip.gown",
                        "compress/gzip/gzip.gown",
                        "hash/crc32/update.gown"
                    )
                }
                "compress/zlib" => {
                    self.flate_signatures(Framing::Zlib);
                    standard_source!(
                        "compress/zlib/reader.gown",
                        "compress/zlib/writer.gown",
                        "hash/adler32/update.gown"
                    )
                }
                "compress/lzw" => {
                    self.lzw_signatures();
                    standard_source!(
                        "compress/lzw/lzw.gown",
                        "compress/lzw/writer.gown",
                        "compress/lzw/reader.gown"
                    )
                }
                "text/tabwriter" => {
                    self.tabwriter_signatures();
                    standard_source!("text/tabwriter/tabwriter.gown")
                }
                "encoding/csv" => {
                    self.csv_signatures();
                    standard_source!(
                        "encoding/csv/writer.gown",
                        "encoding/csv/reader.gown",
                        "encoding/csv/batch.gown",
                        "internal/utf8.gown",
                    )
                }
                "encoding/json" => standard_source!(
                    "encoding/json/json.gown",
                    "encoding/json/object.gown",
                    "encoding/json/scanner.gown",
                    "encoding/json/encode.gown",
                    "encoding/json/indent.gown",
                    "internal/utf8.gown",
                ),
                "bytes" => {
                    self.cursor_signatures("bytes", Ty::BytesReader, Ty::Buffer(Element::Byte));
                    self.byte_buffer_signatures();
                    standard_source!(
                        "bytes/bytes.gown",
                        "internal/reader.gown",
                        "bytes/buffer.gown",
                        "internal/utf8.gown",
                        "bytes/case.gown",
                        "bytes/replace.gown",
                        "bytes/search.gown",
                        "bytes/split.gown",
                        "bytes/iter.gown",
                        "bytes/cut.gown",
                        "internal/size.gown",
                        "internal/word.gown",
                        "internal/fold.gown",
                        "internal/space.gown",
                    )
                }
                "strings" => {
                    self.cursor_signatures("strings", Ty::StringReader, Ty::String);
                    standard_source!(
                        "strings/strings.gown",
                        "internal/reader.gown",
                        "strings/split.gown",
                        "strings/case.gown",
                        "strings/replace.gown",
                        "internal/size.gown",
                        "internal/word.gown",
                        "internal/fold.gown",
                        "strings/search.gown",
                        "strings/iter.gown",
                        "strings/cut.gown",
                        "internal/space.gown",
                    )
                }
                "strconv" if self.options.profile == Profile::Std => standard_source!(
                    "strconv/strconv.gown",
                    "strconv/parse.gown",
                    "strconv/quote.gown",
                    "strconv/float.gown",
                    "strconv/uscale.gown",
                ),
                "strconv" => standard_source!(
                    "strconv/strconv.gown",
                    "strconv/parse.gown",
                    "strconv/quote.gown",
                ),
                "slices" => {
                    standard_source!("slices/slices.gown", "slices/edit.gown", "slices/iter.gown",)
                }
                "math" => standard_source!("math/math.gown"),
                "math/bits" => standard_source!("math/bits/bits.gown"),
                _ => return Err(at.error("E101", format!("unknown package '{path}'"))),
            };
            if !matches!(package, "cmp" | "unicode" | "math" | "bits") {
                self.require_alloc(at)?;
            }
            // Package bodies have their own scope. Only their public signatures
            // participate in argument lowering in the importing file.
            let mut package_scope = Table {
                bundled_gob: path == "encoding/gob",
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
                package_scope.types.insert("Location".into(), Ty::Location);
                package_scope.register("buildLocation", &[word; 2], &[Ty::Location]);
                package_scope.register(
                    "locationParts",
                    &[(Mode::Shared, Ty::Location)],
                    &[Ty::INT; 2],
                );
                package_scope.types.insert("Time".into(), Ty::Instant);
                let ticks = Ty::Channel(crate::Channel {
                    message: crate::Message::Instant,
                    direction: crate::Direction::Receive,
                });
                package_scope.register("timerChannel", &[word; 2], &[ticks]);
                package_scope.constants.insert(
                    "windowsClock".into(),
                    constants::Constant {
                        value: if cfg!(windows) { 1 } else { 0 },
                        ty: Ty::INT,
                        at,
                    },
                );
                package_scope.register(
                    "localEnvironment",
                    &[(Mode::Shared, Ty::String)],
                    &[Ty::Buffer(Element::Byte), Ty::Bool],
                );
                package_scope.register(
                    "keepZone",
                    &[(Mode::Value, Ty::Buffer(Element::Byte)), word],
                    &[Ty::INT],
                );
                package_scope.register("tzByte", &[word], &[Ty::INT]);
                package_scope.register("tzLength", &[], &[Ty::INT]);
                package_scope.register("hostZone", &[word], &[Ty::INT; 8]);
                package_scope.register("nowInstant", &[], &[Ty::Instant]);
                package_scope.register(
                    "shiftInstant",
                    &[(Mode::Shared, Ty::Instant), word],
                    &[Ty::Instant],
                );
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
            if codec == Some(crate::Codec::Bzip2) {
                for (id, &(name, _)) in BZIP2_ERRORS.iter().enumerate().skip(1) {
                    package_scope.constants.insert(
                        name.into(),
                        constants::Constant {
                            value: id as i64,
                            ty: Ty::INT,
                            at,
                        },
                    );
                }
            }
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
            if matches!(
                package,
                "path" | "filepath" | "strconv" | "bufio" | "csv" | "gzip" | "zlib"
            ) {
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
            if package == "csv" {
                package_scope.csv_signatures();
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
            let mut functions = lower_standard(source, &mut package_scope, &mut result)?;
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
                    | "compress/flate"
                    | "compress/lzw"
                    | "compress/gzip"
                    | "compress/zlib"
                    | "text/tabwriter"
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
                    ("csv", "readAll") => "csv.Reader.ReadAll".into(),
                    ("csv", "writeAll") => "csv.Writer.WriteAll".into(),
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
                    ("time", "LocationString") => "time.Location.String".into(),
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
                symbols.insert("buildLocation".into(), "time.buildLocation".into());
                symbols.insert("locationParts".into(), "time.locationParts".into());
                symbols.insert("timerChannel".into(), "time.timerChannel".into());
                symbols.insert("localEnvironment".into(), "internal.rawEnv".into());
                symbols.insert("keepZone".into(), "time.keepZone".into());
                symbols.insert("tzByte".into(), "time.tzByte".into());
                symbols.insert("tzLength".into(), "time.tzLength".into());
                symbols.insert("hostZone".into(), "time.hostZone".into());
                symbols.insert("nowInstant".into(), "time.Now".into());
                symbols.insert("shiftInstant".into(), "time.Time.Add".into());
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
