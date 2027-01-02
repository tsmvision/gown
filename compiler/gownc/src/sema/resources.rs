//! Record cleanup methods, file reservations and checked stream borrows.
use super::*;

impl Table {
    // Resolve the method only after the complete signature pass. A shared
    // receiver keeps the owner intact for the subsequent field releases.
    pub(super) fn register_cleanups(&mut self, records: &[frontend::Record]) -> Result<()> {
        for record in records {
            let Some((method, at)) = &record.cleanup else { continue };
            let ty = self.types[&record.name];
            let symbol = self.method(ty, method, *at)?;
            let expected = format!(
                "declare func (r &{}) {method}() with no result or one error result",
                record.name
            );
            let Some(sig) = self.functions.get(&symbol) else {
                return Err(at.error("E206", format!("missing cleanup method '{}.{method}'", record.name))
                    .help(expected));
            };
            if sig.args != [(Mode::Shared, ty)] || !matches!(sig.ret.as_slice(), [] | [Ty::Error]) {
                return Err(at
                    .error(
                        "E206",
                        "cleanup requires a shared receiver, no arguments and at most one error result",
                    )
                    .help(expected));
            }
            self.cleanup_methods.insert(symbol, *at);
        }
        Ok(())
    }

    pub(super) fn callable_method(&self, ty: Ty, name: &str, at: Span) -> Result<String> {
        let symbol = self.method(ty, name, at)?;
        if let Some(&decl) = self.cleanup_methods.get(&symbol) {
            if self.functions[&symbol].ret == [Ty::Error] {
                return Ok(symbol);
            }
            let mut error = at.error(
                "E206",
                format!("'{name}' runs automatically and cannot be called or deferred explicitly"),
            );
            if matches!(ty.record_id(), Some(id) if id >= self.record_base) {
                error = error.note(decl, "cleanup method designated here");
            }
            return Err(error.help(
                "let the owner leave scope or define a separate operation for explicit use",
            ));
        }
        Ok(symbol)
    }

    pub(super) fn cursor_signatures(&mut self, package: &str, kind: Ty, input: Ty) {
        let shared = (Mode::Shared, kind);
        let cursor = (Mode::Unique, kind);
        let integer = (Mode::Value, Ty::INT);
        let dst = (Mode::Unique, Ty::Buffer(Element::Byte));
        let pair = [Ty::INT, Ty::Error];
        let reader = format!("{package}.Reader");
        self.types.insert(reader.clone(), kind);
        self.register(
            &format!("{package}.NewReader"),
            &[(Mode::Shared, input)],
            &[kind],
        );
        self.register(&format!("{reader}.Len"), &[shared], &[Ty::INT]);
        self.functions
            .insert(format!("{reader}.Read"), read_signature(kind));
        self.register(&format!("{reader}.ReadAt"), &[shared, dst, integer], &pair);
        self.register(&format!("{reader}.ReadByte"), &[cursor], &pair);
        self.register(
            &format!("{reader}.ReadRune"),
            &[cursor],
            &[Ty::INT, Ty::INT, Ty::Error],
        );
        self.register(
            &format!("{reader}.Seek"),
            &[cursor, integer, integer],
            &pair,
        );
        for method in ["UnreadByte", "UnreadRune"] {
            self.register(&format!("{reader}.{method}"), &[cursor], &[Ty::Error]);
        }
    }

    pub(super) fn byte_buffer_signatures(&mut self) {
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
            "bytes.copyN",
            &[write, (Mode::Unique, Ty::READER), integer],
            &[Ty::INT, Ty::Error],
        );
        self.register(
            "bytes.copyViaWriteTo",
            &[(Mode::Unique, Ty::IO_WRITER), write],
            &[Ty::INT, Ty::Error],
        );
        self.register(
            "bytes.Buffer.ReadFrom",
            &[write, (Mode::Unique, Ty::READER)],
            &[Ty::INT, Ty::Error],
        );
        self.register(
            "bytes.Buffer.WriteTo",
            &[write, (Mode::Unique, Ty::IO_WRITER)],
            &[Ty::INT, Ty::Error],
        );
        self.register(
            "bytes.Buffer.Next",
            &[write, integer],
            &[Ty::View(ViewKind::Buffer(Element::Byte))],
        );
        self.functions
            .insert("bytes.Buffer.Read".into(), read_signature(Ty::ByteBuffer));
        self.register("bytes.Buffer.ReadByte", &[write], &[Ty::INT, Ty::Error]);
        self.register("bytes.Buffer.UnreadByte", &[write], &[Ty::Error]);
        self.register(
            "bytes.Buffer.ReadRune",
            &[write],
            &[Ty::INT, Ty::INT, Ty::Error],
        );
        self.register("bytes.Buffer.UnreadRune", &[write], &[Ty::Error]);
        self.register(
            "bytes.Buffer.WriteRune",
            &[write, integer],
            &[Ty::INT, Ty::Error],
        );
        self.register(
            "bytes.Buffer.ReadBytes",
            &[write, integer],
            &[Ty::Buffer(Element::Byte), Ty::Error],
        );
        self.register(
            "bytes.Buffer.ReadString",
            &[write, integer],
            &[Ty::String, Ty::Error],
        );
        self.register("bytes.Buffer.String", &[shared], &[Ty::String]);
        self.register("bytes.Buffer.Reset", &[write], &[]);
        self.register("bytes.Buffer.Truncate", &[write, integer], &[]);
        self.register("bytes.Buffer.WriteByte", &[write, integer], &[Ty::Error]);
        self.functions
            .insert("bytes.Buffer.Write".into(), write_signature(Ty::ByteBuffer));
        self.register(
            "bytes.Buffer.WriteString",
            &[write, (Mode::Shared, Ty::String)],
            &[Ty::INT, Ty::Error],
        );
    }

    pub(super) fn codec_streams(&mut self, codec: crate::Codec) {
        let package = codec.package();
        let encoder = Ty::CodecWriter(codec);
        let decoder = Ty::CodecReader(codec);
        for (constructor, endpoint, result) in [
            ("NewEncoder", Ty::IO_WRITER, encoder),
            ("NewDecoder", Ty::READER, decoder),
        ] {
            let mut args = Vec::new();
            if matches!(codec, crate::Codec::Base32 | crate::Codec::Base64) {
                // Only a checked package selector can produce the alphabet number.
                args.push((Mode::Value, Ty::INT));
            }
            args.push((Mode::Unique, endpoint));
            self.register(&format!("{package}.{constructor}"), &args, &[result]);
        }
        self.functions
            .insert(format!("{package}.encoder.Write"), write_signature(encoder));
        self.functions
            .insert(format!("{package}.decoder.Read"), read_signature(decoder));
        if codec != crate::Codec::Hex {
            self.register(
                &format!("{package}.encoder.Close"),
                &[(Mode::Unique, encoder)],
                &[Ty::Error],
            );
        }
    }

    pub(super) fn logger_signatures(&mut self) {
        self.register("log.SetPrefix", &[(Mode::Value, Ty::TextLiteral)], &[]);
        let integer = (Mode::Value, Ty::INT);
        let prefix = (Mode::Value, Ty::String);
        let text = (Mode::Shared, Ty::String);
        let shared = (Mode::Shared, Ty::Logger);
        let writer = (Mode::Unique, Ty::Logger);
        self.register(
            "log.New",
            &[(Mode::Unique, Ty::IO_WRITER), prefix, integer],
            &[Ty::Logger],
        );
        self.register("log.Logger.Prefix", &[shared], &[Ty::String]);
        self.register("log.Logger.Flags", &[shared], &[Ty::INT]);
        self.register("log.Logger.SetPrefix", &[writer, prefix], &[]);
        self.register("log.Logger.SetFlags", &[writer, integer], &[]);
        self.register("log.Logger.Output", &[writer, integer, text], &[Ty::Error]);
        self.register(
            "log.Logger.Printf",
            &[writer, text, (Mode::Value, Ty::Buffer(Element::Int))],
            &[],
        );
        self.variadic.insert("log.Logger.Printf".into());
    }

    pub(super) fn hex_signatures(&mut self) {
        self.codec_streams(crate::Codec::Hex);
        self.register(
            "hex.Dumper",
            &[(Mode::Unique, Ty::IO_WRITER)],
            &[Ty::HexDumper],
        );
        let dumper = (Mode::Unique, Ty::HexDumper);
        self.register(
            "hex.dumper.Write",
            &[dumper, (Mode::Shared, Ty::Buffer(Element::Byte))],
            &[Ty::INT, Ty::Error],
        );
        self.register("hex.dumper.Close", &[dumper], &[Ty::Error]);
    }

    pub(super) fn buffered_reader_signatures(&mut self) {
        let ty = Ty::BufferedReader;
        let view = Ty::View(ViewKind::Buffer(Element::Byte));
        let reader = (Mode::Unique, ty);
        for (method, value) in [
            ("Peek", view),
            ("ReadSlice", view),
            ("ReadBytes", Ty::Buffer(Element::Byte)),
            ("ReadString", Ty::String),
        ] {
            self.register(
                &format!("bufio.Reader.{method}"),
                &[reader, (Mode::Value, Ty::INT)],
                &[value, Ty::Error],
            );
        }
        self.register(
            "bufio.Reader.ReadLine",
            &[reader],
            &[view, Ty::Bool, Ty::Error],
        );
        let src = (Mode::Unique, Ty::READER);
        let int = (Mode::Value, Ty::INT);
        self.types.insert("bufio.Reader".into(), ty);
        self.register("bufio.NewReader", &[src], &[ty]);
        self.register("bufio.NewReaderSize", &[src, int], &[ty]);
        let direct = (Mode::Unique, reader_writer_to());
        self.register("internal.bufferDirect", &[direct], &[ty]);
        self.register("internal.bufferDirectSize", &[direct, int], &[ty]);
        self.register(
            "internal.bufferCopy",
            &[(Mode::Unique, Ty::IO_WRITER), reader],
            &[Ty::INT, Ty::Error],
        );
        for method in ["Buffered", "Size"] {
            self.register(
                &format!("bufio.Reader.{method}"),
                &[(Mode::Shared, ty)],
                &[Ty::INT],
            );
        }
        self.register(
            "bufio.Reader.Discard",
            &[(Mode::Unique, ty), int],
            &[Ty::INT, Ty::Error],
        );
        for method in [
            "Read",
            "ReadByte",
            "ReadRune",
            "UnreadByte",
            "UnreadRune",
            "WriteTo",
        ] {
            self.functions
                .insert(format!("bufio.Reader.{method}"), io_method(ty, method));
        }
    }

    pub(super) fn flate_signatures(&mut self, framing: Framing) {
        let writer = Ty::FlateWriter(framing);
        let reader = Ty::FlateReader(framing);
        let sink = (Mode::Unique, Ty::IO_WRITER);
        let source = (Mode::Unique, Ty::READER);
        let level = (Mode::Value, Ty::INT);
        let dict = (Mode::Shared, Ty::Buffer(Element::Byte));
        self.types.insert(framing.writer().into(), writer);
        let pair = &[writer, Ty::Error];
        match framing {
            Framing::Raw => {
                self.register("flate.NewWriter", &[sink, level], pair);
                self.register("flate.NewWriterDict", &[sink, level, dict], pair);
                self.register("flate.NewReader", &[source], &[reader]);
                self.register("flate.NewReaderDict", &[source, dict], &[reader]);
            }
            Framing::Gzip => {
                self.types.insert(framing.reader().into(), reader);
                self.register("gzip.NewReader", &[source], &[reader, Ty::Error]);
                self.register("gzip.NewWriter", &[sink], &[writer]);
                self.register("gzip.NewWriterLevel", &[sink, level], pair);
                self.register(
                    "gzip.Reader.Multistream",
                    &[(Mode::Unique, reader), (Mode::Value, Ty::Bool)],
                    &[],
                );
            }
            Framing::Zlib => {
                self.register("zlib.NewWriter", &[sink], &[writer]);
                self.register("zlib.NewWriterLevel", &[sink, level], pair);
                self.register("zlib.NewWriterLevelDict", &[sink, level, dict], pair);
                self.register("zlib.NewReader", &[source], &[reader, Ty::Error]);
                self.register("zlib.NewReaderDict", &[source, dict], &[reader, Ty::Error]);
            }
        }
        self.functions.insert(
            format!("{}.Write", framing.writer()),
            write_signature(writer),
        );
        for op in ["Flush", "Close"] {
            self.register(
                &format!("{}.{op}", framing.writer()),
                &[(Mode::Unique, writer)],
                &[Ty::Error],
            );
        }
        for op in ["Read", "Close"] {
            self.functions
                .insert(format!("{}.{op}", framing.reader()), io_method(reader, op));
        }
    }

    pub(super) fn zip_signatures(&mut self) {
        // Only the archive retains the destination. An entry exclusively
        // borrows that archive, while its name is copied or its header moved.
        let writer = Ty::ZipWriter;
        let receiver = (Mode::Unique, writer);
        let text = (Mode::Shared, Ty::String);
        let header = (Mode::Value, self.types["zip.FileHeader"]);
        let entry = &[Ty::ZipEntry, Ty::Error];
        self.types.insert("zip.Writer".into(), writer);
        self.register("zip.NewWriter", &[(Mode::Unique, Ty::IO_WRITER)], &[writer]);
        self.register("zip.Writer.Create", &[receiver, text], entry);
        self.register("zip.Writer.CreateHeader", &[receiver, header], entry);
        self.register("zip.Writer.SetComment", &[receiver, text], &[Ty::Error]);
        self.register(
            "zip.Writer.SetOffset",
            &[receiver, (Mode::Value, Ty::INT)],
            &[Ty::Error],
        );
        for op in ["Flush", "Close"] {
            self.register(&format!("zip.Writer.{op}"), &[receiver], &[Ty::Error]);
        }
        self.functions
            .insert("zip.entry.Write".into(), write_signature(Ty::ZipEntry));
    }

    pub(super) fn tar_signatures(&mut self) {
        // Header is an ordinary record exported by the bundled package.
        // The adapters retain the endpoint, never a caller's header.
        let header = self.types["tar.Header"];
        let reader = Ty::TarReader;
        let writer = Ty::TarWriter;
        self.types.insert("tar.Reader".into(), reader);
        self.types.insert("tar.Writer".into(), writer);
        self.register("tar.NewReader", &[(Mode::Unique, Ty::READER)], &[reader]);
        self.register("tar.NewWriter", &[(Mode::Unique, Ty::IO_WRITER)], &[writer]);
        self.register(
            "tar.Reader.Next",
            &[(Mode::Unique, reader)],
            &[header, Ty::Error],
        );
        self.register(
            "tar.Writer.WriteHeader",
            &[(Mode::Unique, writer), (Mode::Shared, header)],
            &[Ty::Error],
        );
        self.functions
            .insert("tar.Reader.Read".into(), io_method(reader, "Read"));
        self.functions
            .insert("tar.Writer.Write".into(), io_method(writer, "Write"));
        for op in ["Flush", "Close"] {
            self.register(
                &format!("tar.Writer.{op}"),
                &[(Mode::Unique, writer)],
                &[Ty::Error],
            );
        }
    }

    pub(super) fn lzw_signatures(&mut self) {
        let int = (Mode::Value, Ty::INT);
        for (name, ty, endpoint, method) in [
            ("Reader", Ty::LzwReader, Ty::READER, "Read"),
            ("Writer", Ty::LzwWriter, Ty::IO_WRITER, "Write"),
        ] {
            self.types.insert(format!("lzw.{name}"), ty);
            self.register(
                &format!("lzw.New{name}"),
                &[(Mode::Unique, endpoint), int, int],
                &[ty],
            );
            for operation in [method, "Close"] {
                self.functions
                    .insert(format!("lzw.{name}.{operation}"), io_method(ty, operation));
            }
        }
    }

    pub(super) fn tabwriter_signatures(&mut self) {
        let ty = Ty::TabWriter;
        let int = (Mode::Value, Ty::INT);
        self.types.insert("tabwriter.Writer".into(), ty);
        self.register(
            "tabwriter.NewWriter",
            &[(Mode::Unique, Ty::IO_WRITER), int, int, int, int, int],
            &[ty],
        );
        self.functions
            .insert("tabwriter.Writer.Write".into(), io_method(ty, "Write"));
        self.register(
            "tabwriter.Writer.Flush",
            &[(Mode::Unique, ty)],
            &[Ty::Error],
        );
    }

    pub(super) fn csv_signatures(&mut self) {
        let row = Ty::Owners(crate::OwnedItem::Text, None);
        let records = Ty::Owners(crate::OwnedItem::StringSlice, None);
        let reader = (Mode::Shared, Ty::CsvReader);
        self.types.insert("csv.Reader".into(), Ty::CsvReader);
        self.register(
            "csv.NewReader",
            &[(Mode::Unique, Ty::READER)],
            &[Ty::CsvReader],
        );
        self.register(
            "csv.Reader.Read",
            &[(Mode::Unique, Ty::CsvReader)],
            &[row, Ty::Error],
        );
        self.register(
            "csv.Reader.ReadAll",
            &[(Mode::Unique, Ty::CsvReader)],
            &[records, Ty::Error],
        );
        self.register("csv.Reader.InputOffset", &[reader], &[Ty::INT]);
        self.register(
            "csv.Reader.FieldPos",
            &[reader, (Mode::Value, Ty::INT)],
            &[Ty::INT, Ty::INT],
        );

        let writer = (Mode::Unique, Ty::CsvWriter);
        let fields = (Mode::Shared, row);
        self.types.insert("csv.Writer".into(), Ty::CsvWriter);
        self.register(
            "csv.NewWriter",
            &[(Mode::Unique, Ty::IO_WRITER)],
            &[Ty::CsvWriter],
        );
        self.register("csv.Writer.Write", &[writer, fields], &[Ty::Error]);
        self.register(
            "csv.Writer.WriteAll",
            &[writer, (Mode::Shared, records)],
            &[Ty::Error],
        );
        self.register("csv.Writer.Flush", &[writer], &[]);
        self.register(
            "csv.Writer.Error",
            &[(Mode::Shared, Ty::CsvWriter)],
            &[Ty::Error],
        );
    }

    pub(super) fn buffered_writer_signatures(&mut self) {
        let ty = Ty::BufferedWriter;
        let target = (Mode::Unique, Ty::IO_WRITER);
        let writer = (Mode::Unique, ty);
        let int = (Mode::Value, Ty::INT);
        self.types.insert("bufio.Writer".into(), ty);
        self.register("bufio.NewWriter", &[target], &[ty]);
        self.register("bufio.NewWriterSize", &[target, int], &[ty]);
        for method in ["Available", "Buffered", "Size"] {
            self.register(
                &format!("bufio.Writer.{method}"),
                &[(Mode::Shared, ty)],
                &[Ty::INT],
            );
        }
        self.register("bufio.Writer.Flush", &[writer], &[Ty::Error]);
        self.register(
            "bufio.Writer.WriteRune",
            &[writer, int],
            &[Ty::INT, Ty::Error],
        );
        for method in ["Write", "WriteString", "WriteByte", "ReadFrom"] {
            self.functions
                .insert(format!("bufio.Writer.{method}"), io_method(ty, method));
        }
    }

    pub(super) fn scanner_signatures(&mut self) {
        self.register(
            "bufio.Scanner.Buffer",
            &[
                (Mode::Unique, Ty::Scanner),
                (Mode::Value, Ty::Buffer(Element::Byte)),
                (Mode::Value, Ty::INT),
            ],
            &[],
        );
        self.register(
            "bufio.Scanner.Split",
            &[(Mode::Unique, Ty::Scanner), (Mode::Value, Ty::INT)],
            &[],
        );
        self.functions.insert(
            "bufio.NewScanner".into(),
            Signature {
                args: vec![(Mode::Unique, Ty::READER)],
                ret: vec![Ty::Scanner],
            },
        );
        for (name, mode, result) in [
            ("Scan", Mode::Unique, Ty::Bool),
            ("Text", Mode::Shared, Ty::String),
            (
                "Bytes",
                Mode::Shared,
                Ty::View(ViewKind::Buffer(Element::Byte)),
            ),
            ("Err", Mode::Shared, Ty::Error),
        ] {
            self.functions.insert(
                format!("bufio.Scanner.{name}"),
                Signature {
                    args: vec![(mode, Ty::Scanner)],
                    ret: vec![result],
                },
            );
        }
    }

    pub(super) fn discard_signatures(&mut self) {
        for method in ["Write", "WriteString", "ReadFrom"] {
            self.functions.insert(
                format!("internal.discard.{method}"),
                io_method(Ty::DiscardWriter, method),
            );
        }
    }

    pub(super) fn nop_signatures(&mut self) {
        self.register(
            "io.NopCloser",
            &[(Mode::Unique, Ty::READER)],
            &[Ty::NopReader(false)],
        );
        self.register(
            "internal.nopWithWriterTo",
            &[(Mode::Unique, reader_writer_to())],
            &[Ty::NopReader(true)],
        );
        for (writer, name) in [(false, "io.nop"), (true, "io.nopWriter")] {
            for method in ["Read", "Close"] {
                self.functions.insert(
                    format!("{name}.{method}"),
                    io_method(Ty::NopReader(writer), method),
                );
            }
        }
        self.functions.insert(
            "io.nopWriter.WriteTo".into(),
            io_method(Ty::NopReader(true), "WriteTo"),
        );
        self.register(
            "internal.nopCopy",
            &[
                (Mode::Unique, Ty::IO_WRITER),
                (Mode::Unique, Ty::NopReader(true)),
            ],
            &[Ty::INT, Ty::Error],
        );
    }

    pub(super) fn io_signatures(&mut self) {
        self.nop_signatures();
        self.discard_signatures();
        for (id, &(name, _)) in IO_INTERFACES.iter().enumerate() {
            if name != "io.readerWriterTo" {
                self.types.insert(name.into(), Ty::Interface(id));
            }
        }
        let integer = (Mode::Value, Ty::INT);
        self.types
            .insert("io.OffsetWriter".into(), Ty::OffsetWriter);
        self.register(
            "io.NewOffsetWriter",
            &[(Mode::Unique, Ty::WRITER_AT), integer],
            &[Ty::OffsetWriter],
        );
        for method in ["Write", "WriteAt", "Seek"] {
            self.functions.insert(
                format!("io.OffsetWriter.{method}"),
                io_method(Ty::OffsetWriter, method),
            );
        }
        self.types
            .insert("io.SectionReader".into(), Ty::SectionReader);
        self.register(
            "io.NewSectionReader",
            &[(Mode::Shared, Ty::READER_AT), integer, integer],
            &[Ty::SectionReader],
        );
        for method in ["Read", "ReadAt", "Seek"] {
            self.functions.insert(
                format!("io.SectionReader.{method}"),
                io_method(Ty::SectionReader, method),
            );
        }
        self.register(
            "io.SectionReader.Size",
            &[(Mode::Shared, Ty::SectionReader)],
            &[Ty::INT],
        );
        self.functions.insert(
            "io.multiReader.Read".into(),
            read_signature(Ty::MultiReader),
        );
        self.functions.insert(
            "io.multiWriter.Write".into(),
            write_signature(Ty::MultiWriter),
        );
        let reader = (Mode::Unique, Ty::READER);
        self.register(
            "io.LimitReader",
            &[reader, (Mode::Value, Ty::INT)],
            &[Ty::StreamReader],
        );
        self.register(
            "io.TeeReader",
            &[reader, (Mode::Unique, Ty::IO_WRITER)],
            &[Ty::StreamReader],
        );
        self.functions.insert(
            "io.streamReader.Read".into(),
            read_signature(Ty::StreamReader),
        );
    }

    pub(super) fn file_signatures(&mut self) {
        self.types.insert("os.File".into(), Ty::File);
        for name in ["os.Open", "os.Create"] {
            self.functions.insert(
                name.into(),
                Signature {
                    args: vec![(Mode::Shared, Ty::String)],
                    ret: vec![Ty::File, Ty::Error],
                },
            );
        }
        self.functions
            .insert("os.File.Write".into(), write_signature(Ty::File));
        self.functions
            .insert("os.File.Read".into(), read_signature(Ty::File));
        self.functions.insert(
            "os.File.Close".into(),
            Signature {
                args: vec![(Mode::Value, Ty::File)],
                ret: vec![Ty::Error],
            },
        );
    }
}

// Public method sets from go1.27.5 src/io/io.go. The first four IDs
// are used by library signatures across packages. Each list is sorted for
// method lookup and for projection into smaller borrowed interfaces.
pub(super) const IO_INTERFACES: &[(&str, &[&str])] = &[
    ("io.Reader", &["Read"]),
    ("io.Writer", &["Write"]),
    ("io.ReaderAt", &["ReadAt"]),
    ("io.WriterAt", &["WriteAt"]),
    ("io.Closer", &["Close"]),
    ("io.Seeker", &["Seek"]),
    ("io.ReadWriter", &["Read", "Write"]),
    ("io.ReadCloser", &["Close", "Read"]),
    ("io.WriteCloser", &["Close", "Write"]),
    ("io.ReadWriteCloser", &["Close", "Read", "Write"]),
    ("io.ReadSeeker", &["Read", "Seek"]),
    ("io.WriteSeeker", &["Seek", "Write"]),
    ("io.ReadWriteSeeker", &["Read", "Seek", "Write"]),
    ("io.ReaderFrom", &["ReadFrom"]),
    ("io.WriterTo", &["WriteTo"]),
    ("io.ByteReader", &["ReadByte"]),
    ("io.ByteScanner", &["ReadByte", "UnreadByte"]),
    ("io.RuneReader", &["ReadRune"]),
    ("io.RuneScanner", &["ReadRune", "UnreadRune"]),
    ("io.ReadSeekCloser", &["Close", "Read", "Seek"]),
    ("io.ByteWriter", &["WriteByte"]),
    ("io.StringWriter", &["WriteString"]),
    // Private projection for the optional method in io.NopCloser.
    ("io.readerWriterTo", &["Read", "WriteTo"]),
];

fn reader_writer_to() -> Ty {
    Ty::Interface(
        IO_INTERFACES
            .iter()
            .position(|(name, _)| *name == "io.readerWriterTo")
            .unwrap(),
    )
}

pub(super) fn io_method(ty: Ty, method: &str) -> Signature {
    let receiver = (Mode::Unique, ty);
    let integer = (Mode::Value, Ty::INT);
    let mut sig = Signature {
        args: vec![receiver],
        ret: vec![Ty::INT, Ty::Error],
    };
    match method {
        "Read" => return read_signature(ty),
        "Write" => return write_signature(ty),
        "ReadAt" => {
            sig = read_signature(ty);
            sig.args[0].0 = Mode::Shared;
            sig.args.push(integer);
        }
        "WriteAt" => {
            sig = write_signature(ty);
            sig.args.push(integer);
        }
        "ReadByte" => {}
        "WriteByte" => {
            sig.args.push(integer);
            sig.ret = vec![Ty::Error];
        }
        "WriteString" => sig.args.push((Mode::Shared, Ty::String)),
        "ReadRune" => sig.ret = vec![Ty::INT, Ty::INT, Ty::Error],
        "Close" | "UnreadByte" | "UnreadRune" => sig.ret = vec![Ty::Error],
        "Seek" => sig.args.extend([integer, integer]),
        "ReadFrom" => sig.args.push((Mode::Unique, Ty::READER)),
        "WriteTo" => sig.args.push((Mode::Unique, Ty::IO_WRITER)),
        _ => unreachable!("unknown io method {method}"),
    }
    sig
}

impl Table {
    fn checked_io_method(&self, ty: Ty, name: &str, at: Span) -> Option<String> {
        let symbol = self.method(ty, name, at).ok()?;
        let found = self.functions.get(&symbol)?;
        (found == &io_method(ty, name) && !self.cleanup_methods.contains_key(&symbol))
            .then_some(symbol)
    }

    pub(super) fn has_writer_to(&self, ty: Ty, at: Span) -> bool {
        self.checked_io_method(ty, "Read", at).is_some()
            && self.checked_io_method(ty, "WriteTo", at).is_some()
    }

    // Go's io.WriteString first requires a Writer. A concrete receiver
    // may bypass the byte copy only when both method signatures match.
    pub(super) fn direct_string_writer(&self, ty: Ty, at: Span) -> Option<String> {
        ty.record_id()?;
        self.checked_io_method(ty, "Write", at)?;
        self.checked_io_method(ty, "WriteString", at)
    }
}

pub(super) fn read_signature(ty: Ty) -> Signature {
    Signature {
        args: vec![
            (Mode::Unique, ty),
            (Mode::Unique, Ty::Buffer(Element::Byte)),
        ],
        ret: vec![Ty::INT, Ty::Error],
    }
}

pub(super) fn write_signature(ty: Ty) -> Signature {
    let mut signature = read_signature(ty);
    signature.args[1].0 = Mode::Shared;
    signature
}

impl Builder<'_> {
    pub(super) fn available(&self, s: Slot, at: Span) -> Result<()> {
        if let Some((_, first)) = self.deferred.iter().find(|(op, _)| op.reserves(s)) {
            let name = &self.out.locals[s].name;
            return Err(at.error("E206", format!("'{name}' is reserved for a deferred close"))
                .note(*first, "cleanup registered here")
                .help("keep this owner in place until return or transfer it without scheduling cleanup"));
        }
        Ok(())
    }

    pub(super) fn reserve(&mut self, expr: Expr, at: Span) -> Result<()> {
        let unsupported = || {
            at.error(
                "E206",
                "defer requires an owned file Close() or a designated cleanup method returning error",
            )
        };
        let Value::Call(Some(Receiver::Name(owner)), name, args) = expr.kind else {return Err(unsupported())};
        let slot = self.slot(&owner, at)?;
        let local = &self.out.locals[slot];
        let designated = if local.ty.record_id().is_some() {
            let symbol = self.table.callable_method(local.ty, &name, at)?;
            self.table.cleanup_methods.contains_key(&symbol)
        } else {
            matches!(local.ty, Ty::File | Ty::Conn | Ty::Listener) && name == "Close"
        };
        if !designated || !args.is_empty() || local.mode != Mode::Value {
            return Err(unsupported());
        }
        self.available(slot, at)?;
        self.emit(at, Action::ReserveClose(slot));
        self.deferred.push((Deferred::Release(slot), at));
        Ok(())
    }
}

impl Builder<'_> {
    pub(super) fn discard_member(&self, alias: &str, member: &str) -> bool {
        member == "Discard"
            && !self.vars.contains_key(alias)
            && matches!(self.table.package(alias), Some("io" | "ioutil"))
    }

    pub(super) fn is_discard(&self, arg: &Expr) -> bool {
        matches!(&arg.kind, Value::Read(Path { name, part: Part::Field(member) })
            if self.discard_member(name, member))
    }

    // Never publish a mutable global receiver. Independent writes and
    // adapters receive distinct storage for the lifetime of their frame.
    pub(super) fn fresh_discard(&mut self, at: Span) -> Result<String> {
        let name = format!("$discard.{}", self.out.locals.len());
        let s = self.declare(name.clone(), Ty::DiscardWriter, Mode::Value, at)?;
        self.emit(at, Action::Zero(s));
        Ok(name)
    }
}
