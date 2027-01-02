mod abi;
mod channels;
mod cmp;
mod constants;
mod defer;
mod errors;
mod formatting;
use defer::{CallSite, Deferred};
mod gob;
mod http;
mod interfaces;
mod json;
mod literals;
mod maps;
mod methods;
mod owners;
mod packages;
mod range;
mod reflect;
mod resources;
mod select;
mod selection;
use selection::Control;
mod services;
mod sources;
mod tasks;
mod test_exit;
mod text;
pub(crate) use sources::{lower, valid_path};
use tasks::Tasks;
mod views;
use crate::frontend::{self, Expr, Logic, Part, Path, Receiver, Statement, Stmt, Type, Value};
use crate::mir::*;
use crate::{
    Element, Float, Framing, Integer, Linkage, Mode, Op, Options, Profile, Result, Span, Ty,
    ViewKind,
};
use std::collections::{HashMap, HashSet};
use views::CallResult;

#[derive(Clone, PartialEq, Eq)]
struct Signature {
    args: Vec<(Mode, Ty)>,
    ret: Vec<Ty>,
}
#[derive(Clone)]
struct Generic {
    parameter: String,
    inference: Inference,
    at: Span,
    types: Vec<&'static str>,
}
#[derive(Clone)]
enum Inference {
    // Type-dependent callbacks before the first direct input are marked
    // with None. Their code pointers are resolved once its type is known.
    Scalar {
        prefix: Vec<Option<(Mode, Ty)>>,
        mode: Mode,
    },
    // No direct input. Each listed callback mentions the type parameter.
    Callbacks(Vec<usize>),
}
#[derive(Default)]
struct Table {
    embeds: Vec<(frontend::embed::Binding, Ty)>,
    options: Options,
    generics: HashMap<String, Generic>,
    packages: HashMap<String, String>, // qualifier to canonical package symbol
    local_imports: HashMap<String, String>,
    types: HashMap<String, Ty>,
    constants: HashMap<String, constants::Constant>,
    text_constants: HashMap<String, (&'static str, Span)>,
    record_base: usize,
    interfaces: Vec<interfaces::Spec>,
    interface_base: usize,
    testing: Option<Ty>,
    testing_tb: Option<Ty>,
    track_helpers: std::cell::Cell<bool>,
    test_driver: bool,
    test_stops: std::cell::RefCell<HashSet<String>>,
    bundled_fs: bool,
    // Only checked decoders whose call sites require a whole destination owner.
    owned_output_slot: Option<Slot>,
    bundled_gob: bool,
    fields: std::rc::Rc<Vec<HashMap<String, usize>>>,
    c_records: HashSet<usize>,
    c_imports: HashSet<String>,
    record_fields: RecordFields,
    cleanup_methods: HashMap<String, Span>,
    functions: HashMap<String, Signature>,
    variadic: HashSet<String>,
    // A note in this file must never refer to another module's coordinates.
    function_sites: HashMap<String, Span>,
    workers: HashSet<String>,
}
impl Table {
    fn require_alloc(&self, at: Span) -> Result<()> {
        if self.options.profile == Profile::Core {
            return Err(at.error(
                "E302",
                "owned buffers, strings and maps require the alloc or std profile",
            ));
        }
        Ok(())
    }
    fn resolve(&self, spec: &Type, at: Span) -> Result<Ty> {
        match spec {
            Type::Callback(sig) => sig.resolve(),
            Type::Named(n) if (n == "WalkDirFunc" || n.ends_with(".WalkDirFunc"))
                && self.walk_callback(&self.qualified(n, at)?).is_some() => {
                Err(at.error("E205", "fs.WalkDirFunc is only valid as a synchronous callback parameter"))
            }
            Type::Signal => Ok(Ty::Signal),
            Type::Named(n) if Float::named(n).is_some() => Ok(Ty::Float(Float::named(n).unwrap())),
            Type::Named(n) if Integer::named(n).is_some() => Ok(Integer::named(n).unwrap().ty()),
            Type::Named(n) if n == "string" => {
                self.require_alloc(at)?;
                Ok(Ty::String)
            }
            Type::Named(n) if n == "error" => Ok(Ty::Error),
            Type::Named(n) if n == "bool" => Ok(Ty::Bool),
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::BufferedReader) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed reader and cannot be stored or returned by value"))
                    .help("use r := bufio.NewReader(&mut source) or borrow &mut bufio.Reader"))
            }
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::CsvReader) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed reader and cannot be stored or returned by value"))
                    .help("use r := csv.NewReader(&mut source) or borrow &mut csv.Reader"))
            }
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::CsvWriter) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed writer and cannot be stored or returned by value"))
                    .help("use w := csv.NewWriter(&mut target) or borrow &mut csv.Writer"))
            }
            Type::Named(n) if matches!(self.types.get(self.qualified(n, at)?.as_ref()), Some(Ty::TarReader | Ty::TarWriter | Ty::ZipWriter | Ty::FlateReader(_) | Ty::FlateWriter(_))) => {
                Err(at.error("E205", format!("{n} borrows a stream and cannot be stored or returned by value"))
                    .help("bind the stream locally and pass it by exclusive reference"))
            }
            Type::Named(n)
                if matches!(self.types.get(self.qualified(n, at)?.as_ref()), Some(Ty::LzwWriter | Ty::LzwReader)) =>
            {
                Err(at.error("E205", format!("{n} borrows a stream and cannot be stored or returned by value"))
                    .help("bind the result of lzw.NewWriter or lzw.NewReader locally and pass &mut"))
            }
            Type::Named(n)
                if matches!(self.types.get(self.qualified(n, at)?.as_ref()), Some(Ty::GobEncoder | Ty::GobDecoder)) =>
            {
                Err(at.error("E205", format!("{n} borrows a stream and cannot be stored or returned by value"))
                    .help("bind the result of gob.NewEncoder or gob.NewDecoder locally and pass &mut"))
            }
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::TabWriter) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed writer and cannot be stored or returned by value"))
                    .help("use tabwriter.NewWriter or borrow &mut tabwriter.Writer"))
            }
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::BufferedWriter) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed writer and cannot be stored or returned by value"))
                    .help("use w := bufio.NewWriter(&mut target) or borrow &mut bufio.Writer"))
            }
            Type::Named(n)
                if self.types.get(self.qualified(n, at)?.as_ref()) == Some(&Ty::OffsetWriter) =>
            {
                Err(at.error("E205", format!("{n} needs a borrowed WriterAt and cannot be stored or returned by value"))
                    .help("use w := io.NewOffsetWriter(&mut target, offset) or borrow &mut io.OffsetWriter"))
            }
            Type::Named(n)
                if matches!(
                    self.types.get(self.qualified(n, at)?.as_ref()),
                    Some(Ty::Interface(_))
                ) =>
            {
                Err(at
                    .error(
                        "E205",
                        format!("interface '{n}' cannot be stored or returned by value"),
                    )
                    .help("borrow the receiver for the duration of the call"))
            }
            Type::Named(n) => self
                .types
                .get(self.qualified(n, at)?.as_ref())
                .copied()
                .ok_or_else(|| {
                    let base = n.split('[').next().unwrap();
                    if let Ok(name) = self.qualified(base, at) {
                        let prefix = format!("{name}[");
                        let mut accepted = self
                            .types
                            .keys()
                            .filter_map(|s| s.strip_prefix(&prefix)?.strip_suffix(']'))
                            .collect::<Vec<_>>();
                        if !accepted.is_empty() {
                            accepted.sort_unstable();
                            return at
                                .error("E102", format!("no matching instance of '{n}'"))
                                .help(format!(
                                "supply one of the declared arguments for {base} in brackets: {}",
                                accepted.join(", ")
                            ));
                        }
                    }
                    at.error("E101", format!("unknown type '{n}'"))
                }),
            Type::Array(len, kind) => Ok(Ty::Array(self.dimension(len)?, *kind)),
            Type::Owners(size, spec) => {
                use crate::OwnedItem;
                self.require_alloc(at)?;
                let item=match self.resolve(spec,at)?{
                    Ty::String=>OwnedItem::Text,
                    Ty::Owners(OwnedItem::Text,None)=>OwnedItem::StringSlice,
                    Ty::Owners(OwnedItem::Buffer(Element::Byte),None)=>OwnedItem::ByteSlices,
                    Ty::Buffer(k)=>OwnedItem::Buffer(k),
                    Ty::OwnedRecord(id,l) if l.files==0 && !l.custom_drop=>OwnedItem::Record(id,l),
                    _=>return Err(at.error("E102","expected a string, buffer or owning record without files or custom cleanup")),
                };
                Ok(Ty::Owners(
                    item,
                    size.as_ref().map(|n| self.dimension(n)).transpose()?,
                ))
            }
            Type::Channel(direction, message) => {
                if self.options.profile != Profile::Std {
                    return Err(at.error("E302", "channels require the std profile"));
                }
                let ty = self.resolve(message, at)?;
                let message = crate::Message::from_ty(ty).ok_or_else(|| {
                    at.error("E102", "channel elements must be transferable values")
                        .help("send a scalar, string, buffer or record without files")
                })?;
                Ok(Ty::Channel(crate::Channel {
                    direction: *direction,
                    message,
                }))
            }
            Type::Map(key, item) => {
                use crate::maps::{Entry, Key, Map};
                self.require_alloc(at)?;
                let key = Key::from_ty(self.resolve(key, at)?).ok_or_else(|| {
                    at.error("E102", "expected a string, bool or numeric map key")
                })?;
                let item=Entry::from_ty(self.resolve(item,at)?).ok_or_else(||at.error("E102","expected a scalar, string, buffer, owner slice or owning record as map value"))?;
                Ok(Ty::Map(Map { key, item }))
            }
            Type::Buffer(kind) => {
                self.require_alloc(at)?;
                Ok(Ty::Buffer(*kind))
            }
        }
    }
    fn field(&self, ty: Ty, name: &str, at: Span) -> Result<usize> {
        if ty == Ty::CsvReader {
            return match name {
                "Comma" => Ok(0),
                "Comment" => Ok(1),
                "FieldsPerRecord" => Ok(2),
                "LazyQuotes" => Ok(3),
                "TrimLeadingSpace" => Ok(4),
                _ => Err(at.error("E101", format!("unknown csv.Reader field '{name}'"))),
            };
        }
        if ty == Ty::CsvWriter {
            return match name {
                "Comma" => Ok(0),
                "UseCRLF" => Ok(1),
                _ => Err(at.error("E101", format!("unknown csv.Writer field '{name}'"))),
            };
        }
        let Some(id)=ty.record_id() else{return Err(at.error("E102","expected a struct"))};
        if id < self.record_base && !sources::public(name) {
            return Err(at.error("E101", format!("field '{name}' is private to its package")));
        }
        self.fields[id]
            .get(name)
            .copied()
            .ok_or_else(|| at.error("E101", format!("unknown field '{name}'")))
    }
    fn method(&self, ty: Ty, name: &str, at: Span) -> Result<String> {
        if let Ty::CodecWriter(codec) = ty {
            return Ok(format!("{}.encoder.{name}", codec.package()));
        }
        if let Ty::CodecReader(codec) = ty {
            return Ok(format!("{}.decoder.{name}", codec.package()));
        }
        if let Some(receiver) = match ty {
            Ty::Conn => Some("net.Conn"),
            Ty::Listener => Some("net.Listener"),
            Ty::Timer => Some("time.Timer"),
            Ty::Ticker => Some("time.Ticker"),
            Ty::Location => Some("time.Location"),
            Ty::Instant => Some("time.Time"),
            Ty::BytesReader => Some("bytes.Reader"),
            Ty::StringReader => Some("strings.Reader"),
            Ty::HexDumper => Some("hex.dumper"),
            Ty::BufferedReader => Some("bufio.Reader"),
            Ty::BufferedWriter => Some("bufio.Writer"),
            Ty::CsvReader => Some("csv.Reader"),
            Ty::CsvWriter => Some("csv.Writer"),
            Ty::TabWriter => Some("tabwriter.Writer"),
            Ty::TarReader => Some("tar.Reader"),
            Ty::TarWriter => Some("tar.Writer"),
            Ty::ZipWriter => Some("zip.Writer"),
            Ty::ZipEntry => Some("zip.entry"),
            Ty::LzwWriter => Some("lzw.Writer"),
            Ty::Bzip2Reader => Some("bzip2.reader"),
            Ty::LzwReader => Some("lzw.Reader"),
            Ty::FlateReader(framing) => Some(framing.reader()),
            Ty::FlateWriter(framing) => Some(framing.writer()),
            Ty::GobEncoder => Some("gob.Encoder"),
            Ty::GobDecoder => Some("gob.Decoder"),
            Ty::Logger => Some("log.Logger"),
            Ty::NopReader(false) if name == "WriteTo" => {
                return Err(at
                    .error(
                        "E101",
                        "the reader wrapped by io.NopCloser has no WriteTo method",
                    )
                    .help("use io.Copy with the wrapped reader"));
            }
            Ty::NopReader(false) => Some("io.nop"),
            Ty::NopReader(true) => Some("io.nopWriter"),
            Ty::StreamReader => Some("io.streamReader"),
            Ty::MultiReader => Some("io.multiReader"),
            Ty::MultiWriter => Some("io.multiWriter"),
            Ty::DiscardWriter if matches!(name, "Write" | "WriteString" | "ReadFrom") => {
                Some("internal.discard")
            }
            Ty::DiscardWriter => {
                return Err(at.error("E101", format!("io.Discard has no method '{name}'")))
            }
            Ty::OffsetWriter => Some("io.OffsetWriter"),
            Ty::SectionReader => Some("io.SectionReader"),
            Ty::DecodeError => Some("json.DecodeError"),
            Ty::CorruptInput(crate::Codec::Bzip2) => Some("bzip2.StructuralError"),
            Ty::CorruptInput(crate::Codec::Hex) => Some("hex.InvalidByteError"),
            Ty::Database => Some("sql.DB"),
            Ty::SqlResult => Some("sql.Result"),
            Ty::Context => Some("context.Context"),
            Ty::WaitGroup => Some("sync.WaitGroup"),
            Ty::Mutex => Some("sync.Mutex"),
            Ty::RwMutex => Some("sync.RWMutex"),
            Ty::Once => Some("sync.Once"),
            Ty::Cond => Some("sync.Cond"),
            Ty::SyncMap => Some("sync.Map"),
            Ty::SyncPool => Some("sync.Pool"),
            Ty::Atomic(k) => Some(k.name()),
            Ty::CondLocker => Some("sync.condLocker"),
            Ty::ReadLocker => Some("sync.rlocker"),
            Ty::Row => Some("sql.Row"),
            Ty::Mux => Some("http.ServeMux"),
            Ty::Server => Some("http.Server"),
            Ty::Writer => Some("http.ResponseWriter"),
            Ty::Request => Some("http.Request"),
            Ty::Header => Some("http.Header"),
            _ => None,
        } {
            return Ok(format!("{receiver}.{name}"));
        }
        if ty == Ty::Scanner {
            return Ok(format!("bufio.Scanner.{name}"));
        }
        if let Ty::Interface(id) = ty {
            return self.interface_method(id, name, at);
        }
        if ty == Ty::File {
            return Ok(format!("os.File.{name}"));
        }
        if ty == Ty::ByteBuffer {
            return Ok(format!("bytes.Buffer.{name}"));
        }
        let Some(id)=ty.record_id() else{return Err(at.error("E102","method receiver must be a struct"))};
        if id < self.record_base && !sources::public(name) {
            return Err(at.error("E101", format!("method '{name}' is private to its package")));
        }
        Ok(format!("method.{id}.{name}"))
    }
}
fn builtin(n: &str) -> bool {
    matches!(n, "println" | "len" | "cap" | "make" | "append" | "delete")
}

// A compiler-assisted package can import another bundled package. Keep
// the innermost origin for errors and carry it through the later loan pass.
// Dependencies already have their canonical symbols. Only qualify this
// package's own functions, including callbacks, in the caller.
// Only registered standard library callers get the raw state operations.
// Take their signatures from the already checked DEFLATE implementation.
fn import_flate_state(table: &mut Table, functions: &[Function], allowed: &[&str]) {
    for f in functions {
        if allowed.contains(&f.name.as_str()) {
            table.functions.insert(
                f.name.clone(),
                Signature {
                    args: f.locals[..f.params]
                        .iter()
                        .map(|p| (p.mode, p.ty))
                        .collect(),
                    ret: f.ret.clone(),
                },
            );
        }
    }
}

fn lower_standard(
    source: &'static crate::StandardSource,
    table: &mut Table,
    dependencies: &mut Vec<Function>,
) -> Result<Vec<Function>> {
    let report = |mut error: crate::Diagnostic| {
        error.standard.get_or_insert(source);
        error
    };
    let mut module = frontend::parse(source.joined, true).map_err(report)?;
    let result = table
        .import(
            std::mem::take(&mut module.imports),
            !module.records.is_empty(),
        )
        .map_err(report)?;
    if matches!(
        source.parts[0].0,
        "src/compress/zlib/reader.gown" | "src/compress/gzip/gunzip.gown"
    ) {
        import_flate_state(
            table,
            &result,
            &[
                "flate.initReader",
                "flate.inflate",
                "flate.resetReader",
                "flate.initWriter",
                "flate.write",
                "flate.finish",
            ],
        );
    }
    table.record_fields = record_widths(module.records.iter().map(|r| (None, r)));
    let mut functions = lower_declarations(module, table, &result, &[]).map_err(report)?;
    for function in &mut functions {
        function.standard = Some(source);
    }
    dependencies.extend(result);
    Ok(functions)
}

fn record_widths<'a>(
    records: impl IntoIterator<Item = (Option<&'static str>, &'a frontend::Record)>,
) -> RecordFields {
    use frontend::FieldKind;
    std::rc::Rc::new(
        records
            .into_iter()
            .map(|(package, record)| {
                let mut integers = vec![];
                let mut descriptors = vec![];
                for field in &record.fields {
                    match field.kind {
                        FieldKind::Integer(k) => integers.push(k),
                        FieldKind::String => descriptors.push(Ty::String),
                        FieldKind::Buffer(k) => descriptors.push(Ty::Buffer(k)),
                        FieldKind::File(_)
                        | FieldKind::Nested(_)
                        | FieldKind::Collection(_)
                        | FieldKind::RecordSlice(_) => {}
                    }
                }
                RecordInfo {
                    string_builder: package == Some("strings") && record.name == "Builder",
                    native: None,
                    c_names: record.repr_c.then(|| {
                        std::rc::Rc::new((
                            record.name.clone(),
                            record.fields.iter().map(|f| f.name.clone()).collect(),
                        ))
                    }),
                    integers,
                    descriptors,
                    embedded: vec![],
                    owned: false,
                    nested: vec![],
                    depth: 0,
                    words: 0,
                }
            })
            .collect(),
    )
}

fn lower_declarations(
    module: frontend::Module,
    table: &mut Table,
    bundled: &[Function],
    dependencies: &[Function],
) -> Result<Vec<Function>> {
    let options = table.options;
    let mut result = Vec::new();

    for binding in module.embeds {
        use frontend::embed::Kind;
        table.require_alloc(binding.at)?;
        let ty = match binding.kind {
            Kind::Bytes => Ty::Buffer(Element::Byte),
            Kind::Text => Ty::String,
            Kind::Files => *table
                .types
                .get("embed.FS")
                .ok_or_else(|| binding.at.error("E102", "expected embed.FS"))?,
        };
        table.embeds.push((binding, ty));
    }
    let json = table
        .packages
        .values()
        .any(|p| matches!(p.as_str(), "json" | "jsonv2"));
    let interface_names = module
        .interfaces
        .iter()
        .map(|d| d.name.as_str())
        .collect::<HashSet<_>>();
    for r in &module.records {
        let id = table.fields.len();
        if r.repr_c {
            table.register_c_layout(id, r)?;
        }
        use frontend::FieldKind;
        let mut files = 0;
        for field in &r.fields {
            if let FieldKind::File(package) = &field.kind {
                if table.package(package) != Some("os") {
                    return Err(field
                        .at
                        .error("E101", format!("unknown file type '{package}.File'"))
                        .help("import os and use its local package name"));
                }
                files += 1;
            }
        }
        // Inline children must have a complete, acyclic layout. The
        // storage bound also limits expansion of repeated nested fields.
        let mut children = vec![];
        let mut depth = 0;
        let mut bytes = 0usize;
        for k in &table.record_fields[id].integers {
            let width = k.bits() as usize / 8;
            bytes = (bytes + width - 1) & !(width - 1);
            bytes += width;
        }
        let mut words = (bytes + 7) / 8
            + 3 * table.record_fields[id].descriptors.len()
            + files
            + usize::from(r.cleanup.is_some());
        // Native children use the parent C layout and never need drops.
        let ownership_fields: &[_] = if r.repr_c { &[] } else { &r.fields };
        for field in ownership_fields {
            let collection = match &field.kind {
                FieldKind::Collection(k) => Some(Ty::Owners(*k, None)),
                FieldKind::RecordSlice(name) => {
                    let spec = Type::Owners(None, Box::new(Type::Named(name.clone())));
                    Some(table.resolve(&spec, field.at)?)
                }
                _ => None,
            };
            if let Some(child) = collection {
                if let Ty::Owners(crate::OwnedItem::Record(item, _), None) = child {
                    depth = depth.max(table.record_fields[item].depth + 1);
                    if depth > 32 {
                        return Err(field.at.error("E102", "nested record exceeds 32 levels"));
                    }
                }
                children.push(child);
                words += 3;
                if words > 8192 {
                    return Err(field.at.error("E102", "record exceeds 8192 storage words"));
                }
            }
            if let FieldKind::Nested(n) = &field.kind {
                let key = table.qualified(n, field.at)?;
                let resolved = table.types.get(key.as_ref()).copied();
                if resolved.is_none() && n.contains('.') {
                    return Err(field.at.error("E101", format!("unknown record type '{n}'")));
                }
                if interface_names.contains(n.as_str())
                    || matches!(resolved, Some(Ty::Interface(_)))
                {
                    return Err(field
                        .at
                        .error(
                            "E205",
                            format!("field '{}' cannot store a borrowed interface", field.name),
                        )
                        .help("keep an owned record in the field and borrow it at the call"));
                }
                let child = match resolved {
                    Some(t @ Ty::OwnedRecord(..)) => t,
                    Some(t @ Ty::Record(index, _))
                        if table.record_fields[index].native.is_none() =>
                    {
                        t
                    }
                    _ => {
                        return Err(field
                            .at
                            .error(
                                "E102",
                                format!("invalid nested type for field '{}'", field.name),
                            )
                            .help("declare the child first and use an ordinary Gown record"))
                    }
                };
                let child_id = child.record_id().unwrap();
                if matches!(child, Ty::OwnedRecord(_, layout) if layout.files != 0 || layout.custom_drop)
                {
                    return Err(field.at.error(
                        "E102",
                        "nested records cannot contain files or custom cleanup",
                    ));
                }
                let info = &table.record_fields[child_id];
                depth = depth.max(info.depth + 1);
                words += info.words.max(1);
                if depth > 32 || words > 8192 {
                    return Err(field.at.error(
                        "E102",
                        "nested record exceeds 32 levels or 8192 storage words",
                    ));
                }
                children.push(child);
            }
        }
        let info = &mut std::rc::Rc::make_mut(&mut table.record_fields)[id];
        info.words = words;
        info.depth = depth;
        info.nested = children;
        let mut ordered = r.fields.iter().collect::<Vec<_>>();
        if !r.repr_c {
            ordered.sort_by_key(|f| match f.kind {
                FieldKind::Integer(_) => 0,
                FieldKind::String | FieldKind::Buffer(_) => 1,
                FieldKind::File(_) => 2,
                FieldKind::Nested(_) | FieldKind::Collection(_) | FieldKind::RecordSlice(_) => 3,
            });
        }
        info.embedded = ordered
            .iter()
            .enumerate()
            .filter(|(_, f)| f.embedded)
            .map(|(index, f)| (index, sources::public(&f.name)))
            .collect();
        info.owned = info.native.is_none()
            && (!info.descriptors.is_empty()
                || files != 0
                || info.nested.iter().any(|t| t.needs_release())
                || r.cleanup.is_some());
        let info = &table.record_fields[id];
        let nested = info.nested.len();
        let widths = &info.integers;
        let descriptors = info.descriptors.len();
        let integers = widths.len();
        let ty = if let Some(c) = &info.native {
            Ty::Record(id, c.widest)
        } else if !info.owned {
            let widest = widths
                .iter()
                .copied()
                .chain(info.nested.iter().filter_map(|t| match t {
                    Ty::Record(_, w) => Some(*w),
                    _ => None,
                }))
                .max_by_key(|k| k.bits())
                .unwrap_or(Integer::Int);
            Ty::Record(id, widest)
        } else {
            Ty::OwnedRecord(
                id,
                crate::RecordLayout {
                    integers,
                    descriptors,
                    nested,
                    files,
                    custom_drop: r.cleanup.is_some(),
                },
            )
        };
        if ty.needs_alloc() {
            table.require_alloc(r.at)?;
        }
        if table.packages.contains_key(&r.name)
            || builtin(&r.name)
            || r.name == "main"
            || table.types.insert(r.name.clone(), ty).is_some()
        {
            return Err(r.at.error("E101", "duplicate or reserved type name"));
        }
        let mut fields = HashMap::new();
        // Only owned layouts group fields by the storage they require.
        let mut keys = HashSet::new();
        for (idx, field) in ordered.into_iter().enumerate() {
            if fields.insert(field.name.clone(), idx).is_some() {
                return Err(field.at.error("E101", "duplicate field name"));
            }
            if !keys.insert(&field.key) {
                return Err(field
                    .at
                    .error("E101", format!("duplicate JSON key '{}'", field.key)));
            }
        }
        std::rc::Rc::make_mut(&mut table.fields).push(fields);
        if json
            && !matches!(&info.native, Some(c) if c.depth > 0)
            && info
                .nested
                .iter()
                .all(|child| json::supported(table, *child))
            && files == 0
            && r.cleanup.is_none()
            && widths
                .iter()
                .all(|k| matches!(k, Integer::Int | Integer::Uint32))
        {
            table.functions.insert(json::name(id), json::signature(ty));
        }
    }
    table.register_constants(&module.constants)?;
    table.register_interfaces(module.interfaces)?;
    let mut functions = table.specialize(module.functions)?;
    let mut receivers = HashMap::new();
    for f in &mut functions {
        if f.linkage != Linkage::Internal {
            if f.receiver.is_some()
                || crate::header::reserved(&f.name)
                || f.name.starts_with("gown_net_")
                || f.name == "gown_task_try_pause"
                || matches!(
                    f.name.as_str(),
                    "main"
                        | "printf"
                        | "snprintf"
                        | "_snprintf"
                        | "strtod"
                        | "strtof"
                        | "puts"
                        | "putchar"
                        | "fopen"
                        | "fwrite"
                        | "open"
                        | "close"
                        | "fdopen"
                        | "_open"
                        | "_close"
                        | "_fdopen"
                        | "fclose"
                        | "ferror"
                        | "fgetc"
                        | "__error"
                        | "__errno_location"
                        | "_errno"
                        | "sched_yield"
                        | "SwitchToThread"
                        | "GetTickCount64"
                        | "clock_gettime"
                        | "nanosleep"
                        | "Sleep"
                        | "pthread_create"
                        | "pthread_detach"
                        | "CreateThread"
                        | "CloseHandle"
                        | "calloc"
                        | "free"
                        | "realloc"
                        | "malloc"
                        | "gown_task_submit"
                        | "gown_task_prepare"
                        | "gown_task_suspend"
                        | "gown_task_ready"
                        | "gown_task_notify"
                        | "gown_task_pause"
                        | "gown_alloc_zeroed"
                        | "gown_resize"
                        | "gown_release"
                )
            {
                return Err(f.at.error(
                    "E301",
                    "C functions require a free function and a non-runtime symbol",
                ));
            }
            if f.linkage == Linkage::Import && options.profile != Profile::Std {
                return Err(f
                    .at
                    .error("E302", "importing arbitrary C functions requires std"));
            }
        }
        if let Some(recv) = f.receiver.take() {
            let ty = table.resolve(&recv.ty, recv.at)?;
            if matches!(ty.record_id(), Some(id) if id < table.record_base)
                || matches!(
                    ty,
                    Ty::ByteBuffer
                        | Ty::BytesReader
                        | Ty::StringReader
                        | Ty::SectionReader
                        | Ty::OffsetWriter
                        | Ty::File
                        | Ty::Conn
                        | Ty::Listener
                        | Ty::DecodeError
                        | Ty::ReflectType
                        | Ty::CorruptInput(_)
                        | Ty::Mux
                        | Ty::Server
                        | Ty::Database
                        | Ty::SqlResult
                        | Ty::Context
                        | Ty::Cancel
                        | Ty::CancelCause
                        | Ty::Timer
                        | Ty::Ticker
                        | Ty::WaitGroup
                        | Ty::Mutex
                        | Ty::RwMutex
                        | Ty::Once
                        | Ty::Cond
                        | Ty::CondLocker
                        | Ty::SyncMap
                        | Ty::SyncPool
                        | Ty::Atomic(_)
                        | Ty::ReadLocker
                        | Ty::Location
                        | Ty::Instant
                )
            {
                return Err(recv
                    .at
                    .error("E102", "cannot declare a method on an imported type"));
            }
            if table.field(ty, &f.name, f.at).is_ok() {
                return Err(f.at.error("E101", "method conflicts with a field"));
            }
            f.name = table.method(ty, &f.name, f.at)?;
            if let Type::Named(name) = &recv.ty {
                if name.contains('[') {
                    receivers.insert(
                        f.name.clone(),
                        (recv.at, format!("while checking the method on {name}")),
                    );
                }
            }
            f.args.insert(0, recv);
        }
        if table.generics.contains_key(&f.name)
            || table.constants.contains_key(&f.name)
            || table.packages.contains_key(&f.name)
            || builtin(&f.name)
            || table.functions.contains_key(&f.name)
            || table.types.contains_key(&f.name)
        {
            return Err(f.at.error("E101", "duplicate or reserved function name"));
        }
        let mut ret = f
            .ret
            .iter()
            .map(|t| match t {
                // Let core diagnose the actual allocation expression in a
                // result-producing body before rejecting its return type.
                Type::Buffer(kind) => Ok(Ty::Buffer(*kind)),
                _ => table.resolve(t, f.at),
            })
            .collect::<Result<Vec<_>>>()?;
        if f.borrowed {
            ret = interfaces::view(ret, f.at)?;
        }
        if f.name == "main" && (!f.args.is_empty() || !ret.is_empty()) {
            return Err(f.at.error("E101", "expected func main() with no result"));
        }
        let args = f
            .args
            .iter()
            .map(|p| table.parameter(p))
            .collect::<Result<Vec<_>>>()?;
        if f.linkage != Linkage::Internal {
            table.check_c_signature(f, &args, &ret)?;
            if f.linkage == Linkage::Import {
                table.c_imports.insert(f.name.clone());
            }
        } else if f.name != "main" {
            if f.borrowed {
                views::check_origins(f)?;
            }
            table.workers.insert(f.name.clone());
        }
        if matches!(f.args.last(), Some(p) if p.variadic) {
            table.variadic.insert(f.name.clone());
        }
        table.function_sites.insert(f.name.clone(), f.at);
        table
            .functions
            .insert(f.name.clone(), Signature { args, ret });
    }
    table.register_cleanups(&module.records)?;
    if options.library && table.functions.contains_key("main") {
        return Err(Span { line: 1, column: 1 }
            .error("E101", "a library cannot define the main entry point"));
    }
    if !options.library && !table.functions.contains_key("main") {
        return Err(Span { line: 1, column: 1 }.error("E101", "missing func main()"));
    }
    let mut tasks = Tasks::new(&functions);
    for f in functions {
        if tasks.captured.contains(&f.name) {
            continue;
        }
        let instance = receivers.remove(&f.name).or_else(|| {
            f.name.rsplit_once('.').and_then(|(base, ty)| {
                table
                    .generics
                    .get(base)
                    .map(|generic| (generic.at, format!("while checking {base}[{ty}]")))
            })
        });
        if table.bundled_gob {
            table.owned_output_slot =
                matches!(f.name.as_str(), "decodeBytes" | "decodeString").then_some(1);
        }
        result.push(
            lower_body(f, table, &mut tasks, tasks::Environment::default(), None)
                .and_then(|body| {
                    tasks.lower_workers(table)?;
                    Ok(body)
                })
                .map_err(|mut error| {
                    if let Some(note) = instance {
                        error.related.push(note);
                    }
                    error
                })?,
        );
    }
    result.extend(tasks.generated);
    tasks
        .adapters
        .lower(table, &mut result, dependencies, bundled)?;
    if json {
        json::decoders(table, &module.records, bundled, dependencies, &mut result)?;
    }
    Ok(result)
}

struct Builder<'a> {
    table: &'a Table,
    tasks: &'a mut Tasks,
    vars: HashMap<String, Slot>,
    direct_captures: HashSet<Slot>,
    methods: HashMap<Slot, methods::Bound>,
    pulls: HashMap<Slot, range::pull::Handle>,
    out: Function,
    next: Temp,
    labels: usize,
    controls: Vec<Control>,
    deferred: Vec<(Deferred, Span)>,
    named_results: Vec<Slot>,
}
fn lower_body(
    f: frontend::Function,
    table: &Table,
    tasks: &mut Tasks,
    captured: tasks::Environment,
    worker_name: Option<String>,
) -> Result<Function> {
    let sig = &table.functions[&f.name];
    let mut b = Builder {
        table,
        tasks,
        vars: HashMap::new(),
        direct_captures: captured.direct,
        methods: HashMap::new(),
        pulls: HashMap::new(),
        next: 0,
        labels: 0,
        controls: vec![],
        deferred: vec![],
        named_results: vec![],
        out: Function {
            source: Some(f.at),
            standard: None,
            record_fields: table.record_fields.clone(),
            is_cleanup: table.cleanup_methods.contains_key(&f.name),
            linkage: f.linkage,
            name: worker_name.unwrap_or(f.name),
            ret: sig.ret.clone(),
            params: f.args.len() + captured.locals.len(),
            locals: vec![],
            code: vec![],
        },
    };
    for (p, &(mode, ty)) in f.args.into_iter().zip(&sig.args) {
        b.declare(p.name, ty, mode, p.at)?;
    }
    for local in captured.locals {
        b.declare(local.name, local.ty, local.mode, local.at)?;
    }
    if f.linkage == Linkage::Import {
        return Ok(b.out);
    }
    for (binding, ty) in &table.embeds {
        let slot = b.declare(binding.name.clone(), *ty, Mode::Shared, binding.at)?;
        let files = binding
            .data
            .as_ref()
            .expect("resolved embedded files")
            .clone();
        b.emit(binding.at, Action::Embedded(slot, files));
    }
    for ((at, name), &ty) in f.result_names.into_iter().zip(&sig.ret) {
        if let Some(&previous) = b.vars.get(&name) {
            return Err(at
                .error("E101", format!("duplicate result name '{name}'"))
                .note(b.out.locals[previous].at, "first declared here")
                .help("choose a result name distinct from parameters and other results"));
        }
        let slot = b.declare(name, ty, Mode::Value, at)?;
        b.named_results.push(slot);
        b.emit(at, Action::Zero(slot));
    }
    if !b.block_in(f.body, true)? {
        if !sig.ret.is_empty() {
            return Err(f.at.error(
                "E103",
                format!(
                    "missing return of '{}' on a path through '{}'",
                    sig.ret
                        .iter()
                        .map(|&t| b.type_name(t))
                        .collect::<Vec<_>>()
                        .join(", "),
                    b.out.name
                ),
            ));
        }
        b.finish(f.at);
        b.emit(f.at, Action::Return(vec![]));
    }
    if sig
        .ret
        .iter()
        .any(|t| t.needs_alloc() || matches!(t, Ty::View(_)))
    {
        table.require_alloc(f.at)?;
    }
    Ok(b.out)
}

impl Builder<'_> {
    fn emit(&mut self, at: Span, op: Action) {
        let op = match op {
            Action::Zero(slot) => match self.out.locals[slot].ty {
                Ty::Owners(item, Some(n)) => Action::Vacant(slot, item, n),
                _ => op,
            },
            _ => op,
        };
        self.out.code.push(Instruction { at, op })
    }
    fn temp(&mut self) -> Temp {
        let id = self.next;
        self.next += 1;
        id
    }
    fn label(&mut self) -> Label {
        let id = self.labels;
        self.labels += 1;
        id
    }
    fn declare(&mut self, name: String, ty: Ty, mode: Mode, at: Span) -> Result<Slot> {
        if self.table.packages.contains_key(&name)
            || self.table.generics.contains_key(&name)
            || self.table.constants.contains_key(&name)
            || self.vars.contains_key(&name)
            || self.bound_slot(&name).is_some()
            || self.pull_handle(&name).is_some()
            || self.table.functions.contains_key(&name)
            || self.table.types.contains_key(&name)
            || builtin(&name)
        {
            return Err(at.error("E101", format!("duplicate or reserved name '{name}'")));
        }
        let s = self.out.locals.len();
        self.vars.insert(name.clone(), s);
        self.out.locals.push(Local { at, name, ty, mode });
        Ok(s)
    }
    fn slot(&self, name: &str, at: Span) -> Result<Slot> {
        if self.pull_handle(name).is_some() {
            return Err(at
                .error(
                    "E205",
                    format!("iterator function '{name}' cannot escape its local cursor"),
                )
                .help("call the iterator function in its declaring scope"));
        }
        if let Some(slot) = self.bound_slot(name) {
            return Err(at
                .error(
                    "E205",
                    format!("method value '{name}' cannot escape its receiver"),
                )
                .note(self.out.locals[slot].at, "receiver captured here")
                .help("call the method value locally or pass it to a synchronous Gown callback"));
        }
        self.vars.get(name).copied().ok_or_else(|| {
            let err = at.error("E101", format!("unknown variable '{name}'"));
            if self.out.name.starts_with("literal.") {
                err.help("function literals cannot capture local variables from another function")
            } else {
                err
            }
        })
    }
    fn shared_write_message(&self, slot: Slot) -> String {
        let name = &self.out.locals[slot].name;
        for inst in &self.out.code {
            if matches!(inst.op, Action::Embedded(dst, _) if dst == slot) {
                return format!(
                    "embedded value '{name}' is read-only. Make an owned copy before writing to it"
                );
            }
            if matches!(inst.op,Action::MapBind(dst,..) if dst==slot) {
                return format!("'{name}' is borrowed from a map at line {}. Use maps.Take(&mut m, key) to remove and own the value before writing to it",inst.at.line);
            }
            if let Action::Bind(dst, src, pointer) = inst.op {
                if dst == slot {
                    if pointer.is_some() || self.out.locals[src.slot].mode != Mode::Value {
                        return format!("'{name}' is a shared view from line {}. Make an owned copy before writing to it", inst.at.line);
                    }
                    let owner = &self.out.locals[src.slot].name;
                    if src.index.is_none() {
                        return format!("'{name}' is read-only. For exclusive access, use '{name} := &mut {owner}' at line {}",inst.at.line);
                    }
                    return format!(
                        "'{name}' is read-only. Borrow the element with '&mut' at line {}",
                        inst.at.line
                    );
                }
            }
        }
        let ty = self.type_name(self.out.locals[slot].ty);
        format!("parameter '{name}' is read-only. For exclusive access, declare '{name} &mut {ty}'")
    }
    fn type_name(&self, ty: Ty) -> String {
        match ty {
            Ty::Number(k) => k.name().into(),
            Ty::Float(k) => k.name().into(),
            Ty::Bool => "bool".into(),
            Ty::Callback(sig) => sig.to_string(),
            Ty::Server => "http.Server".into(),
            Ty::Context => "context.Context".into(),
            Ty::Cancel => "context.CancelFunc".into(),
            Ty::CancelCause => "context.CancelCauseFunc".into(),
            Ty::ContextStop => "func() bool".into(),
            Ty::WaitGroup | Ty::GroupTicket => "sync.WaitGroup".into(),
            Ty::Mutex => "sync.Mutex".into(),
            Ty::RwMutex => "sync.RWMutex".into(),
            Ty::Once => "sync.Once".into(),
            Ty::OnceFn(id) => match self.tasks.once_results[id].as_slice() {
                [] => "func()".into(),
                &[ty] => format!("func() {}", self.type_name(ty)),
                &[a, b] => format!("func() ({}, {})", self.type_name(a), self.type_name(b)),
                _ => unreachable!(),
            },
            Ty::Cond => "sync.Cond".into(),
            Ty::SyncMap => "sync.Map".into(),
            Ty::SyncPool => "sync.Pool".into(),
            Ty::Atomic(k) => k.name().into(),
            Ty::CondLocker | Ty::ReadLocker => "sync.Locker".into(),
            Ty::Signal => "struct{}".into(),
            Ty::Timer => "time.Timer".into(),
            Ty::Ticker => "time.Ticker".into(),
            Ty::Location => "time.Location".into(),
            Ty::Instant => "time.Time".into(),
            Ty::File => "os.File".into(),
            Ty::Conn => "net.Conn".into(),
            Ty::Listener => "net.Listener".into(),
            Ty::Scanner => "bufio.Scanner".into(),
            Ty::BufferedReader => "bufio.Reader".into(),
            Ty::BufferedWriter => "bufio.Writer".into(),
            Ty::CsvReader => "csv.Reader".into(),
            Ty::CsvWriter => "csv.Writer".into(),
            Ty::TabWriter => "tabwriter.Writer".into(),
            Ty::TarReader => "tar.Reader".into(),
            Ty::TarWriter => "tar.Writer".into(),
            Ty::ZipWriter => "zip.Writer".into(),
            Ty::ZipEntry => "ZIP entry writer".into(),
            Ty::LzwWriter => "lzw.Writer".into(),
            Ty::Bzip2Reader => "bzip2 reader".into(),
            Ty::LzwReader => "lzw.Reader".into(),
            Ty::FlateReader(framing) => framing.reader().into(),
            Ty::FlateWriter(framing) => framing.writer().into(),
            Ty::GobEncoder => "gob.Encoder".into(),
            Ty::GobDecoder => "gob.Decoder".into(),
            Ty::Logger => "log.Logger".into(),
            Ty::BytesReader => "bytes.Reader".into(),
            Ty::StringReader => "strings.Reader".into(),
            Ty::HexDumper => "hex dumper".into(),
            Ty::CodecWriter(c) => format!("{} encoder", c.package()),
            Ty::CodecReader(c) => format!("{} decoder", c.package()),
            Ty::NopReader(_) => "io.NopCloser reader".into(),
            Ty::StreamReader => "io reader adapter".into(),
            Ty::MultiReader => "io multi-reader".into(),
            Ty::MultiWriter => "io multi-writer".into(),
            Ty::DiscardWriter => "io.Discard".into(),
            Ty::OffsetWriter => "io.OffsetWriter".into(),
            Ty::SectionReader => "io.SectionReader".into(),
            Ty::Interface(id) => self.table.interfaces[id].name.clone(),
            Ty::Writer => "http.ResponseWriter".into(),
            Ty::Request => "http.Request".into(),
            Ty::Header => "http.Header".into(),
            Ty::Row => "sql.Row".into(),
            Ty::SqlResult => "sql.Result".into(),
            Ty::Channel(channel) => {
                let prefix = match channel.direction {
                    crate::Direction::Both => "chan",
                    crate::Direction::Receive => "<-chan",
                    crate::Direction::Send => "chan<-",
                };
                format!("{prefix} {}", self.type_name(channel.message.ty()))
            }
            Ty::Map(m) => format!(
                "map[{}]{}",
                self.type_name(m.key.ty()),
                self.type_name(m.item.ty())
            ),
            Ty::String => "string".into(),
            Ty::Array(n, k) => format!("[{n}]{}", k.name()),
            Ty::Owners(k, size) => format!(
                "[{}]{}",
                size.map(|n| n.to_string()).unwrap_or_default(),
                self.type_name(k.ty())
            ),
            Ty::Buffer(Element::Byte) => "[]byte".into(),
            Ty::Buffer(Element::Int) => "[]int".into(),
            Ty::View(ViewKind::Text) => "&string".into(),
            Ty::View(ViewKind::Buffer(Element::Int)) => "&[]int".into(),
            Ty::View(ViewKind::Buffer(Element::Byte)) => "&[]byte".into(),
            Ty::TextLiteral => "text literal".into(),
            Ty::DecodeError => "json.DecodeError".into(),
            Ty::ReflectType => "reflect.Type".into(),
            Ty::CorruptInput(codec) => codec.error_name().into(),
            Ty::Error => "error".into(),
            ty => self
                .table
                .types
                .iter()
                .find(|(_, t)| **t == ty)
                .map(|(n, _)| {
                    if let Some((package, member)) = n.rsplit_once('.') {
                        if let Some((alias, _)) =
                            self.table.packages.iter().find(|(_, p)| *p == package)
                        {
                            return format!("{alias}.{member}");
                        }
                    }
                    n.clone()
                })
                .unwrap_or_else(|| "unknown type".into()),
        }
    }
    // Active owners are released in reverse declaration order. A moved slot
    // is zeroed by Move, so cleanup of a conditional move can be shared.
    fn release_from(&mut self, start: Slot, at: Span) {
        self.cleanup(start, false, at);
    }
    fn finish(&mut self, at: Span) {
        self.cleanup(0, true, at);
    }
    fn cleanup(&mut self, start: Slot, returning: bool, at: Span) {
        // A buffered writer may still have a deferred Flush. Its eventual
        // release only frees the buffer and never touches the target.
        for s in (start..self.out.locals.len()).rev() {
            let l = &self.out.locals[s];
            if matches!(l.ty, Ty::Scanner | Ty::Logger)
                && l.mode == Mode::Value
                && self.vars.get(&l.name) == Some(&s)
            {
                self.emit(at, Action::Release(Place::local(s)));
            }
        }
        // A nested scope can also start at slot zero. Only function exits
        // run the registered calls, including ones with no local arguments.
        if returning {
            self.run_deferred(at);
        }
        for s in (start..self.out.locals.len()).rev() {
            if self.deferred.iter().any(|(op, _)| op.reserves(s)) {
                continue;
            }
            let l = &self.out.locals[s];
            if !matches!(l.ty, Ty::Scanner | Ty::Logger)
                && l.ty.needs_release()
                && l.mode == Mode::Value
                && self.vars.get(&l.name) == Some(&s)
            {
                self.emit(at, Action::Release(Place::local(s)))
            }
        }
    }
    fn check_borrow(&self, p: Place, at: Span) -> Result<()> {
        if matches!(self.out.ty(p), Ty::Channel(_)) {
            return Err(at.error("E102", "pass the channel handle directly"));
        }
        if p.index.is_some()
            && matches!(
                self.out.locals[p.slot].ty,
                Ty::String | Ty::Buffer(Element::Byte)
            )
        {
            return Err(at.error("E102", "a byte element cannot be borrowed as an int"));
        }
        Ok(())
    }
    // A block ends in a terminator iff all its reachable exits transfer control.
    fn block(&mut self, body: Vec<Stmt>) -> Result<bool> {
        self.block_in(body, false)
    }
    fn block_in(&mut self, body: Vec<Stmt>, outer: bool) -> Result<bool> {
        let start = self.out.locals.len();
        let mut ended = false;
        for s in body {
            if ended {
                return Err(s.at.error("E103", "unreachable statement"));
            }
            ended = self.statement(s)?;
        }
        if outer {
            return Ok(ended);
        }
        if !ended {
            let at = self.out.code.last().map(|i| i.at).unwrap_or_default();
            self.release_from(start, at);
        }
        self.vars.retain(|_, s| *s < start);
        Ok(ended)
    }
    fn statement(&mut self, s: Stmt) -> Result<bool> {
        let at = s.at;
        match s.kind {
            Statement::Unsafe(body) => return self.block(body),
            Statement::Send(channel, arrow, message) => self.send(channel, arrow, message)?,
            Statement::Eval(Expr {
                kind: Value::Receive(channel),
                at,
            }) => {
                let (value, _, ty) = self.receive(*channel, at)?;
                if ty.needs_release() {
                    self.emit(at, Action::Discard(value, ty));
                }
            }
            Statement::Defer(expr, nested) => {
                if self.defer_pull(&expr)? {
                    return Ok(false);
                }
                self.defer(expr, at)?;
                if nested {
                    self.queue_deferred(at)?;
                }
            }
            Statement::Go(expr) => {
                let Value::Call(recv, name, args) = expr.kind else {
                    return Err(expr.at.error("E002", "expected a call after go"));
                };
                self.lower_call(recv, name, args, expr.at, CallSite::Go(at))?;
            }
            Statement::Let(
                name,
                Expr {
                    kind: Value::View(owner, low, high, mode),
                    at: pos,
                },
            ) => {
                let (source, kind, descriptor) = self.slice(owner, low, high, mode, pos)?;
                let dst = self.declare(name, kind.ty(), mode, at)?;
                self.emit(at, Action::Bind(dst, source, descriptor));
            }
            Statement::Let(
                name,
                Expr {
                    kind: Value::Address(path, unique),
                    ..
                },
            ) => {
                let src = self.place(path, at, true)?;
                self.check_borrow(src, at)?;
                // A field projection preserves the receiver's permissions.
                // The loan checker follows it through the enclosing record.
                let parent = &self.out.locals[src.slot];
                // A plain child has its own inline address. Reborrow it
                // for reading while keeping the enclosing field live.
                let shared_child = !unique
                    && parent.ty.record_id().is_some()
                    && matches!(self.out.ty(src), Ty::Record(index, _) if self.table.record_fields[index].native.is_none());
                let projected = src.index.is_some()
                    && (shared_child
                        || (matches!(parent.ty, Ty::OwnedRecord(..))
                            && (matches!(self.out.ty(src), Ty::Buffer(_) | Ty::Owners(_, None))
                                || (!unique && matches!(self.out.ty(src), Ty::OwnedRecord(..)))))
                        || matches!(parent.ty, Ty::Owners(_, None)));
                if parent.mode != Mode::Value && !projected {
                    return Err(at.error("E102", "borrow an owned location directly"));
                }
                if unique && parent.mode == Mode::Shared {
                    return Err(at
                        .error("E203", self.shared_write_message(src.slot))
                        .note(parent.at, "shared receiver declared here"));
                }
                let dst = self.declare(
                    name,
                    self.out.ty(src),
                    if unique { Mode::Unique } else { Mode::Shared },
                    at,
                )?;
                self.emit(at, Action::Bind(dst, src, None));
            }
            Statement::Let(
                name,
                Expr {
                    kind: Value::Call(recv, func, args),
                    at: pos,
                },
            ) if recv.is_some() || !builtin(&func) => {
                let result = self.call(recv, func, args, pos)?;
                match result {
                    CallResult::Header(source, pointer) => {
                        self.bind_header(name, source, pointer, at)?
                    }
                    CallResult::StreamBorrow(kind, streams, temp) => {
                        let dst = self.declare(name, kind, Mode::Value, at)?;
                        self.emit(at, Action::StreamBorrow(dst, streams, temp));
                    }
                    CallResult::View {
                        source,
                        kind,
                        descriptor,
                    } => {
                        let dst = self.declare(name, kind.ty(), Mode::Shared, at)?;
                        self.emit(at, Action::Bind(dst, source, Some(descriptor)));
                    }
                    other => {
                        let (val, ty) = other.value(pos)?;
                        let dst = self.declare(name, ty, Mode::Value, at)?;
                        self.emit(at, Action::Store(Place::local(dst), val))
                    }
                }
            }
            Statement::Let(name, e) if self.is_discard(&e) => {
                let slot = self.declare(name, Ty::DiscardWriter, Mode::Value, at)?;
                self.emit(at, Action::Zero(slot));
            }
            Statement::Let(name, e) => {
                if self.bind_method(&name, &e, at)? {
                    return Ok(false);
                }
                if let Value::Read(path) = &e.kind {
                    if let Some((s, ty, key)) = self.map_path(path, at, false)? {
                        let item = ty.item.ty();
                        if item.needs_release() {
                            let key = self.map_key(key, ty, false)?;
                            let slot = self.map_lookup(s, key, None, at);
                            self.bind_entry(name, s, slot, item, at)?;
                            return Ok(false);
                        }
                    }
                }
                let (val, ty) = self.value(e)?;
                let dst = self.declare(name, ty, Mode::Value, at)?;
                self.emit(at, Action::Store(Place::local(dst), val))
            }
            Statement::Var(name, t, e) => {
                let ty = self.table.resolve(&t, at)?;
                if ty == Ty::Cond && e.is_none() {
                    return Err(at
                        .error("E210", "sync.Cond needs an associated lock")
                        .help("initialize the condition with sync.NewCond(&mut lock)"));
                }
                let val = e.map(|e| self.expected(e, ty)).transpose()?;
                let s = self.declare(name, ty, Mode::Value, at)?;
                self.emit(
                    at,
                    match val {
                        Some(x) => Action::Store(Place::local(s), x),
                        None => Action::Zero(s),
                    },
                )
            }
            Statement::Unpack(names, expr) => self.unpack(names, expr, at, None)?,
            Statement::Multi(paths, exprs) => {
                if paths.len() != exprs.len() {
                    return Err(at.error("E102", "assignment count mismatch"));
                }
                let mut destinations = vec![];
                for path in paths {
                    let p = self.writable(path, at)?;
                    if !self.out.ty(p).is_integer() && self.out.ty(p) != Ty::Bool {
                        return Err(at.error(
                            "E102",
                            "multiple assignment requires integer or bool destinations",
                        ));
                    }
                    destinations.push(p);
                }
                let values = exprs
                    .into_iter()
                    .zip(&destinations)
                    .map(|(e, &p)| self.assignment_value(e, p))
                    .collect::<Result<Vec<_>>>()?;
                for (p, x) in destinations.into_iter().zip(values) {
                    self.emit(at, Action::Store(p, x))
                }
            }
            Statement::Assign(path, e) => {
                if matches!(&path.part,Part::Field(field) if field=="New")
                    && matches!(self.vars.get(&path.name),Some(&s) if self.out.locals[s].ty==Ty::SyncPool)
                {
                    self.pool_factory(path.name, e, at)?;
                    return Ok(false);
                }
                if let Some((s, ty, key)) = self.map_path(&path, at, true)? {
                    // A named key stays available to the RHS until the store.
                    let (key, v) = if matches!(
                        key.kind,
                        Value::Read(Path {
                            part: Part::Whole,
                            ..
                        })
                    ) && ty.key == crate::maps::Key::Text
                    {
                        let v = self.expected(e, ty.item.ty())?;
                        (self.map_key(key, ty, true)?, v)
                    } else {
                        let key = self.map_key(key, ty, true)?;
                        (key, self.expected(e, ty.item.ty())?)
                    };
                    self.emit(at, Action::MapSet(s, key, Some(v)));
                    return Ok(false);
                }
                let dest = self.writable(path, at)?;
                if dest.index.is_none() {
                    self.available(dest.slot, at)?;
                }
                let val = self.assignment_value(e, dest)?;
                if self.out.ty(dest).needs_release() {
                    if self.out.locals[dest.slot].mode != Mode::Value
                        && !matches!(self.out.locals[dest.slot].ty, Ty::OwnedRecord(..))
                        && self.table.owned_output_slot != Some(dest.slot)
                    {
                        return Err(at.error("E102", "only an owner can replace the collection"));
                    }
                    self.emit(at, Action::Release(dest));
                }
                self.emit(at, Action::Store(dest, val));
            }
            Statement::Update(path, op, rhs) => {
                // Keep the evaluated index or map key through the store. Rebuilding
                // the source expression would repeat calls and ownership transfers.
                if let Some((s, ty, key)) = self.map_path(&path, at, true)? {
                    let kind = ty.item.ty();
                    let key = self.map_key(key, ty, true)?;
                    let old = self.map_lookup(s, key.clone(), None, at);
                    let new = if kind == Ty::String && matches!(op, Op::Add) {
                        // A map lookup lends its descriptor until the concatenation
                        // finishes. Only the subsequent store can resize the map.
                        let slot = self.out.locals.len();
                        self.out.locals.push(Local {
                            name: String::new(),
                            ty: kind,
                            mode: Mode::Shared,
                            at,
                        });
                        self.emit(at, Action::MapBind(slot, Place::local(s), old));
                        self.append_text(Place::local(slot), rhs, at)?
                    } else {
                        self.update(at, op, Operand::Temp(old), kind, rhs)?
                    };
                    self.emit(at, Action::MapSet(s, key, Some(new)));
                    return Ok(false);
                }
                let dest = self.writable(path, at)?;
                if self.out.ty(dest) == Ty::String && matches!(op, Op::Add) {
                    let local = &self.out.locals[dest.slot];
                    if !matches!(
                        (local.ty, local.mode),
                        (Ty::String, Mode::Value) | (Ty::OwnedRecord(..), _)
                    ) {
                        return Err(at.error("E102", "only an owner can replace the string"));
                    }
                    let result = self.append_text(dest, rhs, at)?;
                    self.emit(at, Action::Release(dest));
                    self.emit(at, Action::Store(dest, result));
                    return Ok(false);
                }
                let src = self.load(dest, at);
                let res = self.update(at, op, src, self.out.ty(dest), rhs)?;
                self.emit(at, Action::Store(dest, res));
            }
            Statement::Return(mut exprs) => {
                // A bare return reads the original result slots in signature
                // order. Use ordinary expression lowering so moves, active
                // loans and deferred close reservations are checked here.
                if exprs.is_empty() {
                    for &slot in &self.named_results {
                        let result = &self.out.locals[slot];
                        let visible = self.vars[&result.name];
                        if visible != slot {
                            return Err(at
                                .error(
                                    "E103",
                                    format!("result '{}' is hidden at this return", result.name),
                                )
                                .note(result.at, "named result declared here")
                                .note(self.out.locals[visible].at, "this binding hides the result")
                                .help("rename the inner binding or return explicit values"));
                        }
                        exprs.push(Expr {
                            at,
                            kind: Value::Read(Path {
                                name: result.name.clone(),
                                part: Part::Whole,
                            }),
                        });
                    }
                }
                if let [Ty::View(kind)] = self.out.ret.as_slice() {
                    if exprs.len() == 1 {
                        self.return_view(exprs.pop(), *kind, at)?;
                        return Ok(true);
                    }
                }
                // Go 1 ORETURN permits one call to supply the complete result
                // list. Its checked MIR temporaries already own the outputs.
                // Forward them together before running the caller's cleanup.
                let expected = self.out.ret.len();
                let count_error = |got: usize| {
                    at.error(
                        "E103",
                        format!("expected {expected} return values, got {got}"),
                    )
                };
                let mut results = Vec::with_capacity(expected);
                if expected > 1 && exprs.len() == 1 {
                    let expr = exprs.pop().unwrap();
                    let Value::Call(recv, name, args) = expr.kind else {
                        return Err(count_error(1));
                    };
                    if recv.is_none() && builtin(&name) {
                        return Err(count_error(1));
                    }
                    let outputs = match self.call(recv, name, args, expr.at)? {
                        CallResult::Many(values) => values,
                        CallResult::BorrowedMany { values, .. }
                            if matches!(values.first(), Some((_, Ty::ZipEntry))) =>
                        {
                            return Err(expr
                                .at
                                .error("E205", "a ZIP entry cannot outlive its archive writer")
                                .help("write the entry in this scope and return the error"));
                        }
                        CallResult::BorrowedMany { values, .. }
                            if matches!(
                                values.first(),
                                Some((_, Ty::FlateWriter(_) | Ty::FlateReader(_)))
                            ) =>
                        {
                            return Err(expr
                                .at
                                .error(
                                    "E205",
                                    "a compressed stream and its status cannot escape the endpoint loan",
                                )
                                .help("close the stream in this scope and return the error"));
                        }
                        CallResult::BorrowedMany { .. } => {
                            return Err(expr
                                .at
                                .error("E205", "a reader window cannot escape with its status")
                                .help("use bytes.Clone on the window before returning it"));
                        }
                        CallResult::Void => return Err(count_error(0)),
                        _ => return Err(count_error(1)),
                    };
                    if outputs.len() != expected {
                        return Err(count_error(outputs.len()));
                    }
                    for (i, (temp, ty)) in outputs.into_iter().enumerate() {
                        self.check_result_type(i, ty, expr.at)?;
                        results.push(Operand::Temp(temp));
                    }
                } else {
                    if exprs.len() != expected {
                        return Err(count_error(exprs.len()));
                    }
                    for (i, expr) in exprs.into_iter().enumerate() {
                        let pos = expr.at;
                        let (value, actual) = self.contextual(expr, self.out.ret[i])?;
                        self.check_result_type(i, actual, pos)?;
                        results.push(value);
                    }
                }
                self.finish(at);
                self.emit(at, Action::Return(results));
                return Ok(true);
            }

            Statement::Eval(e) => {
                let Value::Call(recv,name,mut args)=e.kind else{return Err(at.error("E102","expected a function call"))};
                if recv.is_none()
                    && name == "close"
                    && !self.table.functions.contains_key("close")
                    && !self.vars.contains_key("close")
                    && self.pull_handle("close").is_none()
                {
                    if args.len() != 1 {
                        return Err(at.error("E102", "close requires one channel"));
                    }
                    let (channel, _) = self.channel_operand(args.pop().unwrap(), at, true)?;
                    self.emit(at, Action::CloseChannel(channel));
                } else if recv.is_none() && name == "delete" {
                    self.delete(&args, at)?;
                } else if recv.is_none() && name == "println" {
                    if self.table.options.profile != Profile::Std {
                        return Err(at.error("E302", "println requires the std profile"));
                    }
                    if args.len() != 1 {
                        return Err(at.error("E102", "println takes one argument"));
                    }
                    let arg = self.table.resolve_text(args.pop().unwrap());
                    if let Value::Text(t) = arg.kind {
                        self.emit(at, Action::Text(t))
                    } else if let Some(slot) = self.string_place(&arg) {
                        self.emit(at, Action::PrintString(slot))
                    } else {
                        let pos = arg.at;
                        let (x, ty) = match arg.kind {
                            Value::View(..) => {
                                let slot = self.view_slot(arg, pos)?;
                                if self.out.locals[slot].ty != Ty::String {
                                    return Err(pos.error(
                                        "E102",
                                        "println expects an integer, a string or an error",
                                    ));
                                }
                                self.emit(pos, Action::PrintString(Place::local(slot)));
                                return Ok(false);
                            }
                            Value::Call(recv, func, args) if recv.is_some() || !builtin(&func) => {
                                match self.call(recv, func, args, pos)? {
                                    CallResult::View {
                                        source,
                                        kind: ViewKind::Text,
                                        descriptor,
                                    } => {
                                        let slot = self.inline_view(
                                            source,
                                            Ty::String,
                                            Some(descriptor),
                                            Mode::Shared,
                                            pos,
                                        );
                                        self.emit(pos, Action::PrintString(Place::local(slot)));
                                        return Ok(false);
                                    }
                                    other => other.value(pos)?,
                                }
                            }
                            _ => self.value(arg)?,
                        };
                        if ty == Ty::String {
                            let p = self.temporary_string(x, pos);
                            self.emit(pos, Action::PrintString(p));
                            self.emit(pos, Action::Release(p));
                        } else if ty == Ty::Error {
                            self.emit(at, Action::PrintError(x));
                        } else {
                            let (x, kind) = self.printable(x, ty, pos)?;
                            self.emit(at, Action::Print(x, kind));
                        }
                    }
                } else {
                    let results = match self.call(recv, name, args, at)? {
                        // A handle may own storage even while it borrows a stream.
                        // Discard its owned part when no binding takes the result.
                        CallResult::Value(Operand::Temp(t), ty)
                        | CallResult::StreamBorrow(ty, _, t) => vec![(t, ty)],
                        CallResult::Many(results)
                        | CallResult::BorrowedMany {
                            values: results, ..
                        } => results,
                        _ => vec![],
                    };
                    for (t, ty) in results.into_iter().rev() {
                        if ty.needs_release() {
                            self.emit(at, Action::Discard(t, ty));
                        }
                    }
                }
            }
            Statement::Switch(init, tag, cases) => return self.switch(at, init, tag, cases),
            Statement::Select(cases) => return self.select(at, cases),
            Statement::If(init, cond, yes, no) => {
                let start = self.out.locals.len();
                let outer = self.header_bindings(init, "an if")?;

                let test = self.expected(cond, Ty::Bool)?;
                let (then_label, else_label, join) = (self.label(), self.label(), self.label());
                self.emit(at, Action::Branch(test, then_label, else_label));
                self.emit(at, Action::Label(then_label));
                let a = self.block(yes)?;
                if !a {
                    self.emit(at, Action::Jump(join))
                }
                self.emit(at, Action::Label(else_label));
                let b = self.block(no)?;
                if !b {
                    self.emit(at, Action::Jump(join))
                }
                if !a || !b {
                    self.emit(at, Action::Label(join));
                    self.release_from(start, at);
                }
                self.vars.retain(|_, s| *s < start);
                self.vars.extend(outer);
                return Ok(a && b);
            }
            Statement::Range(names, source, body) => self.range_loop(at, names, source, body)?,
            Statement::For(init, cond, step, body) => {
                let start = self.out.locals.len();
                if let Some(s) = init {
                    self.statement(*s)?;
                }
                let (test, run, post, end) =
                    (self.label(), self.label(), self.label(), self.label());
                self.emit(at, Action::Jump(test));
                self.emit(at, Action::Label(test));
                if let Some(c) = cond {
                    let x = self.expected(c, Ty::Bool)?;
                    self.emit(at, Action::Branch(x, run, end));
                } else {
                    self.emit(at, Action::Jump(run))
                }
                self.emit(at, Action::Label(run));
                self.push_control(Some(post), end);
                if !self.block(body)? {
                    self.emit(at, Action::Jump(post))
                }
                self.controls.pop();
                self.emit(at, Action::Label(post));
                if let Some(s) = step {
                    if matches!(s.kind, Statement::Let(..) | Statement::Unpack(..)) {
                        return Err(s.at.error("E102", "loop update cannot declare a variable"));
                    }
                    self.statement(*s)?;
                }
                self.emit(at, Action::Jump(test));
                self.emit(at, Action::Label(end));
                self.release_from(start, at);
                self.vars.retain(|_, s| *s < start);
            }
            Statement::Break | Statement::Continue => {
                self.transfer(at, matches!(s.kind, Statement::Break))?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    // Always evaluate the entire initializer in the outer scope first.
    fn hide_for_header(
        &mut self,
        name: &str,
        at: Span,
        outer: &mut Vec<(String, Slot)>,
    ) -> Result<()> {
        if let Some(prev) = self.vars.remove(name) {
            let local = &self.out.locals[prev];
            if local.ty.needs_release() || matches!(local.ty, Ty::View(_)) {
                return Err(at
                    .error(
                        "E101",
                        "cannot shadow an owner or a view in a short initializer",
                    )
                    .note(local.at, format!("'{name}' is declared here"))
                    .help("choose a different name for the inner binding"));
            }
            outer.push((name.to_owned(), prev));
        }
        Ok(())
    }
    fn check_result_type(&self, i: usize, actual: Ty, at: Span) -> Result<()> {
        let expected = self.out.ret[i];
        if actual != expected {
            return Err(at.error(
                "E103",
                format!(
                    "return value {} requires '{}', got '{}'",
                    i + 1,
                    self.type_name(expected),
                    self.type_name(actual)
                ),
            ));
        }
        Ok(())
    }

    fn unpack(
        &mut self,
        names: Vec<String>,
        expr: Expr,
        at: Span,
        outer: Option<&mut Vec<(String, Slot)>>,
    ) -> Result<()> {
        if names.iter().all(|name| name == "_") {
            return Err(at
                .error("E101", "a short declaration needs at least one new name")
                .help("bind a result or use a call statement to discard every result"));
        }
        let mut loan = None;
        let mut origin = None;
        let values = if let Value::Call(recv, name, args) = expr.kind {
            if let Some(Receiver::Name(alias)) = &recv {
                if self.table.package(alias) == Some("iter")
                    && matches!(name.as_str(), "Pull" | "Pull2")
                {
                    return self.bind_pull(names, name == "Pull2", args, expr.at, outer);
                }
            }
            if recv.is_none() && builtin(&name) {
                return Err(expr
                    .at
                    .error("E102", "this built-in does not return multiple values"));
            }
            match self.call(recv, name, args, expr.at)? {
                CallResult::Many(values) => values,
                CallResult::BorrowedMany { source, values } => {
                    origin = Some(source);
                    values
                }
                _ => {
                    return Err(expr
                        .at
                        .error("E102", "expected a call with multiple results"))
                }
            }
        } else if names.len() == 2 {
            if let Value::Receive(channel) = expr.kind {
                let (value, ok, ty) = self.receive(*channel, expr.at)?;
                vec![(value, ty), (ok, Ty::Bool)]
            } else {
                self.comma_ok(expr, &mut loan)?
            }
        } else {
            return Err(expr
                .at
                .error("E102", "expected a call with multiple results"));
        };

        if names.len() != values.len() {
            return Err(at.error(
                "E102",
                format!("{} names for {} results", names.len(), values.len()),
            ));
        }
        if let Some(hidden) = outer {
            for name in &names {
                self.hide_for_header(name, at, hidden)?;
            }
        }
        // Bind the retained values first, then release discarded owners in
        // the same reverse result order as a standalone call statement.
        let mut discarded = Vec::new();
        for (name, (t, ty)) in names.into_iter().zip(values) {
            // A fallible stream constructor returns its handle and an error.
            // Handles borrow the first argument. ZIP entries have no storage
            // to release when discarded, unlike compression streams.
            if let (Some(source), Ty::ZipEntry | Ty::FlateWriter(_) | Ty::FlateReader(_)) =
                (origin, ty)
            {
                if name == "_" {
                    if ty.needs_release() {
                        discarded.push((t, ty));
                    }
                } else {
                    let slot = self.declare(name, ty, Mode::Value, at)?;
                    self.emit(at, Action::StreamBorrow(slot, vec![source], t));
                }
                continue;
            }
            if let (Some(source), Ty::View(kind)) = (origin, ty) {
                if name != "_" {
                    let dst = self.declare(name, kind.ty(), Mode::Shared, at)?;
                    self.emit(at, Action::Bind(dst, source, Some(t)));
                }
                continue;
            }
            if let Some((source, entry)) = loan {
                if entry == t {
                    if name != "_" {
                        self.bind_entry(name, source, t, ty, at)?;
                    }
                    continue;
                }
            }
            if name == "_" {
                if ty.needs_release() {
                    discarded.push((t, ty));
                }
            } else {
                let dst = self.declare(name, ty, Mode::Value, at)?;
                self.emit(at, Action::Store(Place::local(dst), Operand::Temp(t)));
            }
        }
        for (t, ty) in discarded.into_iter().rev() {
            self.emit(at, Action::Discard(t, ty));
        }
        Ok(())
    }
    fn string_place(&self, e: &Expr) -> Option<Place> {
        let Value::Read(Path { name, part }) = &e.kind else { return None };
        let &s = self.vars.get(name)?;
        let place = match part {
            Part::Whole => Place::local(s),
            Part::Field(field) => {
                let idx = self.table.field(self.out.locals[s].ty, field, e.at).ok()?;
                Place::element(s, Operand::Literal(idx as i64))
            }
            _ => return None,
        };
        (self.out.ty(place) == Ty::String).then_some(place)
    }
    // Preserve the distinction between a borrowed result and a fresh owner.
    // A caller that only reads the text releases fresh owners after the call.
    fn call_argument(
        &mut self,
        result: CallResult,
        pos: Span,
        lends_text: bool,
        temporary_strings: &mut Vec<Place>,
    ) -> Result<Argument> {
        let p = match result {
            CallResult::View {
                source,
                kind: ViewKind::Text,
                descriptor,
            } => Place::local(self.inline_view(
                source,
                Ty::String,
                Some(descriptor),
                Mode::Shared,
                pos,
            )),
            CallResult::Value(_, Ty::String) if lends_text => {
                return Err(pos
                    .error(
                        "E205",
                        "a returned string view would outlive this temporary",
                    )
                    .help("bind the owned string to a local before borrowing it"));
            }
            CallResult::Value(value, Ty::String) => {
                let p = self.temporary_string(value, pos);
                temporary_strings.push(p);
                p
            }
            other => {
                let (v, ty) = other.value(pos)?;
                return Ok(Argument::Value(v, ty, pos));
            }
        };
        Ok(Argument::Borrow(p, false, pos))
    }

    // Direct calls and synchronous visitors lend the same kinds of text.
    // Only an owning expression adds a release after the call.
    fn text_parameter(
        &mut self,
        arg: Expr,
        lends_text: bool,
        receiver: bool,
        temporary_strings: &mut Vec<Place>,
    ) -> Result<Argument> {
        let pos = arg.at;
        let result = match arg.kind {
            Value::Text(text) if lends_text => {
                return Ok(Argument::Borrow(self.static_text(text, pos), false, pos));
            }
            Value::Text(text) => return Ok(Argument::StaticString(text)),
            Value::Call(recv, name, args) => self.call(recv, name, args, pos)?,
            Value::Binary(Op::Add, ..) => {
                let (value, ty) = self.value(arg)?;
                CallResult::Value(value, ty)
            }
            Value::View(..) => {
                let s = self.view_slot(arg, pos)?;
                if self.out.locals[s].ty != Ty::String {
                    return Err(pos.error("E102", "borrowed type does not match parameter"));
                }
                return Ok(Argument::Borrow(Place::local(s), false, pos));
            }
            _ => {
                return Ok(self
                    .borrow_argument(arg, Mode::Shared, Some(Ty::String), receiver)?
                    .0)
            }
        };
        let nested = self.call_argument(result, pos, lends_text, temporary_strings)?;
        if let Argument::Value(_, actual, _) = nested {
            return Err(pos.error(
                "E102",
                format!("expected 'string', got '{}'", self.type_name(actual)),
            ));
        }
        Ok(nested)
    }

    fn string_arg(&self, e: &Expr) -> Option<Argument> {
        if let Some(text) = self.table.text(e) {
            return Some(Argument::StaticString(text.into()));
        }
        self.string_place(e)
            .map(|p| Argument::Borrow(p, false, e.at))
    }
    fn writable(&mut self, path: Path, at: Span) -> Result<Place> {
        if matches!(path.part, Part::Raw { write: false, .. }) {
            return Err(at
                .error("E202", "a raw write requires exclusive access")
                .help("use &mut on the original storage if no other borrow is live"));
        }
        let dest = self.place(path, at, false)?;
        if dest.index.is_some() && self.out.locals[dest.slot].ty == Ty::String {
            return Err(at
                .error("E202", "string bytes are immutable")
                .help("use []byte for writable storage"));
        }
        if self.out.locals[dest.slot].mode == Mode::Shared {
            return Err(at.error("E202", self.shared_write_message(dest.slot)).note(
                self.out.locals[dest.slot].at,
                "read-only access starts here",
            ));
        }
        Ok(dest)
    }
    fn place(&mut self, path: Path, at: Span, borrow: bool) -> Result<Place> {
        if self.cond_field(&path).is_some() {
            return Err(at
                .error(
                    if borrow { "E102" } else { "E202" },
                    "condition field L is a read-only lock handle",
                )
                .help("use c.L.Lock(), c.L.Unlock() or bind the handle with lock := c.L"));
        }
        if self.timer_source(&path).is_some() {
            return Err(at
                .error(
                    if borrow { "E102" } else { "E202" },
                    "timer field C is a read-only channel",
                )
                .help("copy the receive handle with ch := timer.C"));
        }
        if let (Some(package), Part::Field(member)) = (self.table.package(&path.name), &path.part) {
            if crate::mir::package_error(package, member)
                || (package == "io" && member == "EOF")
                || (matches!(package, "os" | "fs") && FileError::named(member).is_some())
            {
                return Err(at
                    .error(
                        "E202",
                        format!("'{}.{member}' is a read-only package error", path.name),
                    )
                    .help("copy the error to a local before changing it"));
            }
        }
        if matches!(&path.part, Part::Field(member) if self.discard_member(&path.name, member)) {
            return Err(at
                .error(
                    "E202",
                    format!("{}.Discard has no mutable global storage", path.name),
                )
                .help("pass the writer directly or bind a local with :="));
        }
        let declaration = self
            .table
            .constant(&path)
            .map(|value| value.at)
            .or_else(|| self.table.text_constant(&path).map(|(_, site)| site));
        if let Some(site) = declaration {
            let error = if borrow {
                at.error("E102", "a constant has no storage to borrow")
            } else {
                at.error("E202", "cannot assign to a constant")
            };
            return Err(error
                .note(site, "constant introduced here")
                .help("initialize a local variable from the constant first"));
        }
        let slot = self.slot(&path.name, at)?;
        let local = &self.out.locals[slot];
        if matches!(local.ty, Ty::Callback(..)) {
            return Err(at
                .error("E205", "a callback parameter cannot be stored or borrowed")
                .note(local.at, "the callback is valid only during this call")
                .help("invoke it or pass it to a matching callback parameter"));
        }
        let index = match path.part {
            Part::Whole
                if borrow || local.mode == Mode::Value || self.direct_captures.contains(&slot) =>
            {
                None
            }
            Part::Deref
                if !borrow
                    && local.mode != Mode::Value
                    && !self.direct_captures.contains(&slot) =>
            {
                None
            }
            Part::Raw { write, offset } => {
                if borrow {
                    return Err(at
                        .error("E205", "a raw access cannot lend a reference")
                        .help("borrow the original variable directly"));
                }
                let p = self.raw_place(slot, write, offset, at)?;
                let mode = if write { Mode::Unique } else { Mode::Shared };
                let view = self.inline_view(p, self.out.ty(p), None, mode, at);
                return Ok(Place::local(view));
            }

            Part::Field(field) => Some(Operand::Literal(
                self.table.field(local.ty, &field, at)? as i64
            )),
            Part::Index(i) => {
                let ty = local.ty;
                if matches!(ty, Ty::Map(_)) {
                    return Err(at.error("E102", "map entries have no address and cannot be simultaneous assignment targets")
                        .help("read with value := m[key] or use maps.Take(&mut m, key) for ownership"));
                }
                if !matches!(
                    ty,
                    Ty::Array(..) | Ty::Owners(..) | Ty::Buffer(_) | Ty::String
                ) {
                    return Err(at.error("E102", "expected an array or buffer"));
                }
                let pos = i.at;
                let idx = self.wide_integer(*i)?;
                if let Ty::Array(n, _) | Ty::Owners(_, Some(n)) = ty {
                    if let Operand::Literal(v) = idx {
                        if v < 0 || v as usize >= n {
                            return Err(pos
                                .error("E104", format!("index {v} is out of bounds for length {n}"))
                                .help("use an index at least zero and less than the length"));
                        }
                    } else {
                        self.emit(pos, Action::Bounds(idx, n))
                    }
                }
                Some(idx)
            }
            _ => return Err(at.error("E102", "expected a value or dereferenced reference")),
        };
        Ok(Place { slot, index })
    }
    fn load(&mut self, src: Place, at: Span) -> Operand {
        let t = self.temp();
        self.emit(at, Action::Load(t, src));
        Operand::Temp(t)
    }
    fn update(&mut self, at: Span, op: Op, old: Operand, ty: Ty, rhs: Expr) -> Result<Operand> {
        if !ty.is_integer() {
            if !matches!(ty, Ty::Float(_)) {
                return Err(at.error(
                    "E102",
                    "arithmetic assignment requires a numeric destination",
                ));
            }
            if !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div) {
                return Err(at.error("E102", "this operator requires integer operands"));
            }
        }
        let pos = rhs.at;
        let value = match op {
            Op::Shl | Op::Shr => self.shift_count(rhs)?,
            _ => self.expected(rhs, ty)?,
        };
        Ok(self.compute(pos, op, old, value, ty))
    }
    fn compute(&mut self, at: Span, op: Op, a: Operand, b: Operand, ty: Ty) -> Operand {
        let t = self.temp();
        self.emit(at, Action::Compute(t, op, a, b, ty));
        Operand::Temp(t)
    }
    fn owns_destination(&self, input: &Expr) -> bool {
        match &input.kind {
            Value::Address(p, true) if matches!(p.part, Part::Whole | Part::Field(_)) => {
                matches!(self.vars.get(&p.name), Some(&slot) if self.out.locals[slot].mode == Mode::Value)
            }
            _ => false,
        }
    }

    fn argument_type(&self, dst: &Expr) -> Option<Ty> {
        if self.is_discard(dst) {
            return Some(Ty::DiscardWriter);
        }
        if self.table.text(dst).is_some() {
            return Some(Ty::String);
        }
        let (Value::Address(p,_)|Value::Read(p))=&dst.kind else{return None};
        let slot = *self.vars.get(&p.name)?;
        let ty = self.out.locals[slot].ty;
        match &p.part {
            Part::Whole => Some(ty),
            Part::Field(field) => {
                let i = self.table.field(ty, field, dst.at).ok()?;
                Some(
                    self.out
                        .ty(Place::element(slot, Operand::Literal(i as i64))),
                )
            }
            Part::Index(_) if matches!(ty, Ty::Array(_, Integer::Uint32)) => Some(Ty::UINT32),
            _ => None,
        }
    }

    fn wide_integer(&mut self, e: Expr) -> Result<Operand> {
        let at = e.at;
        let (v, ty) = self.value(e)?;
        self.widen(v, ty, at)
    }
    fn widen(&mut self, v: Operand, ty: Ty, at: Span) -> Result<Operand> {
        let Ty::Number(k)=ty else {return Err(at.error("E102","expected an integer"))};
        self.convert(v, k, Integer::Int, at)
    }
    fn printable(&mut self, x: Operand, ty: Ty, at: Span) -> Result<(Operand, Ty)> {
        if ty == Integer::Uint64.ty() || matches!(ty, Ty::Float(_)) {
            Ok((x, ty))
        } else {
            Ok((self.widen(x, ty, at)?, Ty::INT))
        }
    }
    fn float_cast(&mut self, x: Operand, from: Ty, to: Ty, at: Span) -> Result<Operand> {
        if from == to {
            return Ok(x);
        }
        if !matches!(from, Ty::Number(_) | Ty::Float(_)) {
            return Err(at.error("E102", "expected a numeric operand"));
        }
        if let Operand::Literal(n) = x {
            return Ok(Operand::Literal(Float::convert(from, to, n, at, true)?));
        }
        let t = self.temp();
        self.emit(at, Action::FloatCast(t, x, from, to));
        Ok(Operand::Temp(t))
    }
    fn convert(&mut self, v: Operand, from: Integer, to: Integer, at: Span) -> Result<Operand> {
        if from == to {
            return Ok(v);
        }
        if let Operand::Literal(n) = v {
            constants::check_range(from.number(n), to, at)?;
            return Ok(v);
        }
        let t = self.temp();
        self.emit(at, Action::Convert(t, v, from, to));
        Ok(Operand::Temp(t))
    }
    fn shift_count(&mut self, e: Expr) -> Result<Operand> {
        let at = e.at;
        let (x, ty) = self.value(e)?;
        if ty != Integer::Uint64.ty() {
            return self.widen(x, ty, at);
        }
        if let Operand::Literal(n) = x {
            return Ok(Operand::Literal(if n < 0 { 64 } else { n }));
        }
        let t = self.temp();
        self.emit(at, Action::ShiftCount(t, x));
        Ok(Operand::Temp(t))
    }
    fn contextual(&mut self, e: Expr, ty: Ty) -> Result<(Operand, Ty)> {
        let at = e.at;
        if ty == Ty::ReflectType && matches!(e.kind, Value::Nil) {
            return Ok((Operand::Literal(0), ty));
        }
        if matches!(ty, Ty::Channel(_)) && matches!(e.kind, Value::Nil) {
            return Ok((Operand::Nil, ty));
        }
        if let (Ty::Float(k), Value::Real(s)) = (ty, &e.kind) {
            return Ok((Operand::Literal(k.literal(s, at)?), ty));
        }
        let result = self.value(e)?;
        if let ((Operand::Literal(n), Ty::INT), Ty::Float(k)) = (result, ty) {
            return Ok((Operand::Literal(k.integer(Integer::Int, n)), ty));
        }
        if let (Ty::Channel(from), Ty::Channel(to)) = (result.1, ty) {
            if from.direction == crate::Direction::Both && from.message == to.message {
                return Ok((result.0, ty));
            }
        }
        if let ((Operand::Literal(n), Ty::INT), Ty::Number(k)) = (result, ty) {
            constants::check_range(n as i128, k, at)?;
            return Ok((Operand::Literal(n), ty));
        }
        Ok(result)
    }
    // Byte buffer reads keep their existing int type. Widen a standalone
    // byte only when writing an element of that buffer.
    fn element_value(&mut self, e: Expr, bytes: bool) -> Result<Operand> {
        if !bytes {
            return self.expected(e, Ty::INT);
        }
        let at = e.at;
        let (v, ty) = self.value(e)?;
        if ty == Ty::INT || ty == Integer::Uint8.ty() {
            self.widen(v, ty, at)
        } else {
            Err(at.error(
                "E102",
                format!("expected 'int' or 'byte', got '{}'", self.type_name(ty)),
            ))
        }
    }
    fn assignment_value(&mut self, e: Expr, p: Place) -> Result<Operand> {
        if p.index.is_some() && self.out.locals[p.slot].ty == Ty::Buffer(Element::Byte) {
            self.element_value(e, true)
        } else {
            self.expected(e, self.out.ty(p))
        }
    }
    fn expected(&mut self, e: Expr, ty: Ty) -> Result<Operand> {
        let at = e.at;
        let (v, actual) = self.contextual(e, ty)?;
        if actual != ty {
            return Err(at.error(
                "E102",
                format!(
                    "expected '{}', got '{}'",
                    self.type_name(ty),
                    self.type_name(actual)
                ),
            ));
        }
        Ok(v)
    }
    fn logical(&mut self, at: Span, op: Logic, mut terms: Vec<Expr>) -> Result<Operand> {
        // Every early edge has the same result. The final term only
        // executes on the path where no earlier operand determined it.
        let stop = matches!(op, Logic::Or);
        let join = self.label();
        let result = Place::local(self.out.locals.len());
        self.out.locals.push(Local {
            name: String::new(),
            ty: Ty::Bool,
            mode: Mode::Value,
            at,
        });
        self.emit(at, Action::Store(result, Operand::Literal(i64::from(stop))));
        let last = terms.pop().unwrap();
        for term in terms {
            let pos = term.at;
            let value = self.expected(term, Ty::Bool)?;
            let next = self.label();
            let (yes, no) = if stop { (join, next) } else { (next, join) };
            self.emit(pos, Action::Branch(value, yes, no));
            self.emit(pos, Action::Label(next));
        }
        let pos = last.at;
        let value = self.expected(last, Ty::Bool)?;
        self.emit(pos, Action::Store(result, value));
        self.emit(pos, Action::Jump(join));
        self.emit(at, Action::Label(join));
        Ok(self.load(result, at))
    }

    fn pack_buffer(
        &mut self,
        kind: Element,
        items: Vec<Expr>,
        at: Span,
        mut conversion: Option<&mut Operand>,
    ) -> Result<(Operand, Ty)> {
        self.table.require_alloc(at)?;
        let n = Operand::Literal(items.len() as i64);
        let t = self.temp();
        // Only direct, in-range constants can bypass the individual
        // value checks and left-to-right evaluation of a mixed literal.
        if kind == Element::Byte && !items.is_empty() {
            let bytes: Option<Vec<_>> = items
                .iter()
                .map(|e| match e.kind {
                    Value::Int(n) => u8::try_from(n).ok(),
                    _ => None,
                })
                .collect();
            if let Some(bytes) = bytes {
                self.emit(at, Action::ByteLiteral(t, bytes));
                return Ok((Operand::Temp(t), Ty::Buffer(kind)));
            }
        }
        self.emit(at, Action::Make(t, kind, n, n));
        let s = self.out.locals.len();
        let ty = Ty::Buffer(kind);
        self.out.locals.push(Local {
            at,
            name: String::new(),
            ty,
            mode: Mode::Value,
        });
        self.emit(at, Action::Store(Place::local(s), Operand::Temp(t)));
        for (i, item) in items.into_iter().enumerate() {
            let pos = item.at;
            let v = if let Some(failure) = conversion.as_deref_mut() {
                self.sql_argument(item, i, failure)?
            } else {
                self.element_value(item, kind == Element::Byte)?
            };
            self.emit(
                pos,
                Action::Store(Place::element(s, Operand::Literal(i as i64)), v),
            );
        }
        let result = self.temp();
        self.emit(at, Action::Move(result, s));
        Ok((Operand::Temp(result), ty))
    }
    fn value(&mut self, e: Expr) -> Result<(Operand, Ty)> {
        let e = self.table.resolve_text(e);
        let at = e.at;
        if let Value::Read(Path {
            name,
            part: Part::Field(field),
        }) = &e.kind
        {
            if let Some(package) = self.table.package(name) {
                if crate::mir::package_error(package, field) {
                    let symbol = format!("internal.{package}.{field}");
                    let t = self.temp();
                    self.emit(at, Action::Call(vec![(t, Ty::Error)], symbol, vec![]));
                    return Ok((Operand::Temp(t), Ty::Error));
                }
                if matches!(package, "io" | "bufio") && field.starts_with("Err") {
                    return Err(at.error("E101", format!("unknown package error '{name}.{field}'")));
                }
            }
        }
        Ok(match e.kind {
            Value::Layout(query, path) => {
                let n = self.native_layout(query, path, at)?;
                (Operand::Literal(n as i64), Ty::INT)
            }
            Value::Spread(_) => {
                return Err(at.error("E102", "a spread argument requires a variadic function"))
            }
            Value::Instance(..) => {
                return Err(at
                    .error(
                        "E102",
                        "a specialized function requires a callback parameter",
                    )
                    .help("pass the function as a callback or call it with arguments"))
            }
            Value::Function(_) => {
                return Err(at.error("E102", "a function literal requires a callback parameter"))
            }
            Value::Nil => (Operand::Nil, Ty::Error),
            Value::Signal => (Operand::Literal(0), Ty::Signal),
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if self.table.package(&name) == Some("context")
                && matches!(field.as_str(), "Canceled" | "DeadlineExceeded") =>
            {
                let t = self.temp();
                self.emit(at, Action::ContextError(t, field == "DeadlineExceeded"));
                (Operand::Temp(t), Ty::Error)
            }
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if field == "ErrBadPattern"
                && matches!(self.table.package(&name), Some("path" | "filepath")) =>
            {
                let kind = if self.table.package(&name) == Some("path") {
                    PathKind::Slash
                } else {
                    PathKind::Host
                };
                let t = self.temp();
                self.emit(at, Action::BadPattern(t, kind));
                (Operand::Temp(t), Ty::Error)
            }
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if field == "ErrLength" && self.table.package(&name) == Some("hex") => {
                let t = self.temp();
                self.emit(
                    at,
                    Action::Call(vec![(t, Ty::Error)], "hex.oddLength".into(), vec![]),
                );
                (Operand::Temp(t), Ty::Error)
            }
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if field == "ErrNoRows" && self.table.package(&name) == Some("sql") => {
                let t = self.temp();
                self.emit(at, Action::NoRows(t));
                (Operand::Temp(t), Ty::Error)
            }
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if field == "EOF" && self.table.package(&name) == Some("io") => {
                let t = self.temp();
                self.emit(at, Action::EndOfFile(t));
                (Operand::Temp(t), Ty::Error)
            }
            Value::Text(text) => {
                self.table.require_alloc(at)?;
                let t = self.temp();
                self.emit(at, Action::OwnedText(t, text));
                (Operand::Temp(t), Ty::String)
            }
            Value::Read(Path {
                name,
                part: Part::Field(field),
            }) if matches!(self.table.package(&name), Some("os" | "fs"))
                && field.starts_with("Err") =>
            {
                let cause = FileError::named(&field).ok_or_else(|| {
                    at.error("E101", format!("unknown file status '{name}.{field}'"))
                })?;
                let t = self.temp();
                self.emit(at, Action::FileError(t, cause));
                (Operand::Temp(t), Ty::Error)
            }
            Value::Real(s) => (
                Operand::Literal(Float::F64.literal(&s, at)?),
                Ty::Float(Float::F64),
            ),
            Value::FloatCast(k, expr) => {
                let to = Ty::Float(k);
                if let Value::Real(s) = &expr.kind {
                    return Ok((Operand::Literal(k.literal(s, at)?), to));
                }
                let (x, from) = self.value(*expr)?;
                (self.float_cast(x, from, to, at)?, to)
            }
            Value::Negative(expr) => {
                let (x, ty) = self.value(*expr)?;
                let value = match (x, ty) {
                    (Operand::Literal(n), Ty::Float(k)) => Operand::Literal(k.negative(n)),
                    (_, Ty::Float(k)) => {
                        let t = self.temp();
                        self.emit(at, Action::FloatNeg(t, x, k));
                        Operand::Temp(t)
                    }
                    (Operand::Literal(n), Ty::Number(k)) => {
                        Operand::Literal(constants::typed(Op::Sub, 0, n, k, at)?)
                    }
                    (_, Ty::Number(_)) => self.compute(at, Op::Sub, Operand::Literal(0), x, ty),
                    _ => return Err(at.error("E102", "negation requires a numeric operand")),
                };
                (value, ty)
            }
            Value::Convert(kind, expr) => {
                let (input, source) = self.value(*expr)?;
                if matches!(source, Ty::CorruptInput(codec) if codec != crate::Codec::Bzip2)
                    && kind == Integer::Int
                {
                    return Ok((input, Ty::INT));
                }
                if matches!(source, Ty::Float(_)) {
                    return Ok((self.float_cast(input, source, kind.ty(), at)?, kind.ty()));
                }
                if !source.is_integer() {
                    return Err(at.error("E102", "integer conversion requires an integer operand"));
                }
                let value = self.convert(input, source.integer(), kind, at)?;
                (value, kind.ty())
            }
            Value::Int(v) => (Operand::Literal(v), Ty::INT),
            Value::Large(v) => (Operand::Literal(v as i64), Integer::Uint64.ty()),
            Value::Bool(v) => (Operand::Literal(i64::from(v)), Ty::Bool),
            Value::Complement(e) => {
                let (x, ty) = self.value(*e)?;
                let mask = constants::mask(ty, at)?;
                let v = match x {
                    Operand::Literal(n) => Operand::Literal(n ^ mask),
                    _ => self.compute(at, Op::BitXor, x, Operand::Literal(mask), ty),
                };
                (v, ty)
            }
            Value::Not(e) => {
                let v = self.expected(*e, Ty::Bool)?;
                (
                    self.compute(at, Op::Eq, v, Operand::Literal(0), Ty::Bool),
                    Ty::Bool,
                )
            }
            Value::Read(path) => {
                if let Some(value) = self.table.constant(&path) {
                    return Ok((Operand::Literal(value.value), value.ty));
                }
                if let Some(slot) = self.cond_field(&path) {
                    let lock = self.cond_lock_argument(slot, at)?;
                    let t = self.temp();
                    self.emit(
                        at,
                        Action::Call(vec![(t, Ty::CondLocker)], "sync.share".into(), vec![lock]),
                    );
                    return Ok((Operand::Temp(t), Ty::CondLocker));
                }
                if let Some(slot) = self.timer_source(&path) {
                    return Ok(self.timer_output(slot, at));
                }
                if let Some((s, ty, key)) = self.map_path(&path, at, false)? {
                    let item = ty.item.ty();
                    if item.needs_release() {
                        return Err(at.error("E205","map lookup lends its value").help("bind the lookup with := or use maps.Take(&mut m, key) to move the value"));
                    }
                    let key = self.map_key(key, ty, false)?;
                    return Ok((Operand::Temp(self.map_lookup(s, key, None, at)), item));
                }
                if matches!(path.part, Part::Whole) {
                    if let Some(&slot) = self.vars.get(&path.name) {
                        let local = &self.out.locals[slot];
                        if local.mode != Mode::Value && local.ty == Ty::String {
                            return Err(at.error("E205", "a borrowed string cannot become an owner")
                                .note(local.at, "borrowed string declared here")
                                .help("accept &string or use strings.Clone to make an independent copy"));
                        }
                    }
                }
                let p = self.place(path, at, false)?;
                let ty = self.out.ty(p);
                if ty == Ty::OffsetWriter {
                    return Err(at
                        .error(
                            "E205",
                            "an offset writer cannot move away from its borrowed WriterAt",
                        )
                        .help("pass the offset writer by exclusive reference"));
                }
                if matches!(
                    ty,
                    Ty::BytesReader
                        | Ty::StringReader
                        | Ty::CodecReader(_)
                        | Ty::StreamReader
                        | Ty::NopReader(_)
                        | Ty::SectionReader
                        | Ty::MultiReader
                ) {
                    return Err(at
                        .error("E205", "a reader cannot move away from its borrowed input")
                        .help(
                            "use the reader in its declaring scope or pass an exclusive reference",
                        ));
                }
                if ty == Ty::MultiWriter {
                    return Err(
                        at.error("E205", "a multi-writer must stay with its borrowed writers")
                    );
                }
                if matches!(ty, Ty::CodecWriter(_)) {
                    return Err(at
                        .error(
                            "E205",
                            "an encoder cannot move away from its borrowed writer",
                        )
                        .help(
                            "use the encoder in its declaring scope or pass an exclusive reference",
                        ));
                }
                if ty == Ty::BufferedReader {
                    return Err(at
                        .error(
                            "E205",
                            "a buffered reader cannot move away from its borrowed source",
                        )
                        .help("keep it in its declaring scope or pass &mut bufio.Reader"));
                }
                if ty == Ty::CsvReader {
                    return Err(at
                        .error(
                            "E205",
                            "a CSV reader cannot move away from its borrowed source",
                        )
                        .help("keep it in its declaring scope or pass &mut csv.Reader"));
                }
                if ty == Ty::CsvWriter {
                    return Err(at
                        .error(
                            "E205",
                            "a CSV writer cannot move away from its borrowed target",
                        )
                        .help("flush it in its declaring scope or pass &mut csv.Writer"));
                }
                if let Ty::FlateWriter(framing) = ty {
                    return Err(at
                        .error(
                            "E205",
                            format!(
                                "a {} writer cannot move away from its borrowed output",
                                framing.package()
                            ),
                        )
                        .help(format!("pass &mut {}", framing.writer())));
                }
                if ty == Ty::Bzip2Reader {
                    return Err(at
                        .error(
                            "E205",
                            "a bzip2 reader cannot move away from its borrowed input",
                        )
                        .help("pass &mut io.Reader"));
                }
                if let Ty::FlateReader(framing) = ty {
                    return Err(at
                        .error(
                            "E205",
                            format!(
                                "a {} reader cannot move away from its borrowed input",
                                framing.package()
                            ),
                        )
                        .help("pass &mut io.ReadCloser"));
                }
                if matches!(ty, Ty::ZipWriter | Ty::ZipEntry) {
                    return Err(at
                        .error(
                            "E205",
                            "a ZIP writer cannot move away from its borrowed destination",
                        )
                        .help("pass &mut zip.Writer or borrow the entry as &mut io.Writer"));
                }
                if matches!(ty, Ty::TarWriter | Ty::TarReader) {
                    return Err(at
                        .error(
                            "E205",
                            "a tar stream cannot move away from its borrowed endpoint",
                        )
                        .help("pass &mut tar.Reader or &mut tar.Writer"));
                }
                if matches!(ty, Ty::LzwWriter | Ty::LzwReader) {
                    return Err(at
                        .error(
                            "E205",
                            "an LZW stream cannot move away from its borrowed endpoint",
                        )
                        .help("pass &mut lzw.Reader or &mut lzw.Writer"));
                }
                if matches!(ty, Ty::GobEncoder | Ty::GobDecoder) {
                    return Err(at
                        .error(
                            "E205",
                            "a gob handle cannot move away from its borrowed stream",
                        )
                        .help("pass &mut gob.Encoder or &mut gob.Decoder"));
                }
                if ty == Ty::TabWriter {
                    return Err(at
                        .error(
                            "E205",
                            "a tab writer cannot move away from its borrowed target",
                        )
                        .help("flush it in its declaring scope or pass &mut tabwriter.Writer"));
                }
                if ty == Ty::BufferedWriter {
                    return Err(at
                        .error(
                            "E205",
                            "a buffered writer cannot move away from its borrowed target",
                        )
                        .help("flush it in its declaring scope or pass &mut bufio.Writer"));
                }
                if ty == Ty::Logger {
                    return Err(at
                        .error("E205", "a logger cannot move away from its borrowed writer")
                        .help("use the logger in its declaring scope"));
                }
                if ty == Ty::HexDumper {
                    return Err(at
                        .error(
                            "E205",
                            "a hex dumper cannot move away from its borrowed writer",
                        )
                        .help("write and close the dumper in the scope that created it"));
                }
                if ty == Ty::Scanner {
                    return Err(at
                        .error(
                            "E205",
                            "a scanner cannot move away from its borrowed reader",
                        )
                        .help("use Text() for an owned copy of the current line"));
                }
                if matches!(ty, Ty::Interface(_) | Ty::Writer | Ty::Request | Ty::Header) {
                    return Err(at.error(
                        "E205",
                        format!("a {} borrow cannot become a value", self.type_name(ty)),
                    ));
                }
                if matches!(
                    ty,
                    Ty::Mutex
                        | Ty::RwMutex
                        | Ty::Once
                        | Ty::Cond
                        | Ty::SyncMap
                        | Ty::SyncPool
                        | Ty::Atomic(_)
                ) {
                    return Err(at
                        .error(
                            "E205",
                            format!("{} cannot be copied or moved", self.type_name(ty)),
                        )
                        .help("use the original binding or pass a mutable reference"));
                }
                if ty == Ty::WaitGroup {
                    return Err(at
                        .error("E205", "a wait group cannot be copied or moved")
                        .help("use the original group or pass it by reference"));
                }
                if ty.shared_handle() || matches!(ty, Ty::OnceFn(_)) {
                    return Ok((self.load(p, at), ty));
                }
                if ty.needs_release() {
                    self.available(p.slot, at)?;
                    if let (Ty::Owners(_, size), Some(index)) =
                        (self.out.locals[p.slot].ty, p.index)
                    {
                        if self.out.locals[p.slot].mode != Mode::Value {
                            return Err(at.error(
                                "E205",
                                "cannot take an element out of a borrowed collection",
                            ));
                        }
                        if size.is_none() {
                            return Err(at.error("E205","reading this element as a value would duplicate its owner")
                               .help("borrow the element or use slices.Take(&mut items, index) to remove it"));
                        }
                        if !matches!(index, Operand::Literal(_)) {
                            return Err(at
                                .error("E205", "moving an array element needs a constant index")
                                .help("use a literal index or borrow the element"));
                        }
                        let t = self.temp();
                        self.emit(at, Action::TakeOwner(t, p));
                        return Ok((Operand::Temp(t), ty));
                    }
                    if p.index.is_some() {
                        let local = &self.out.locals[p.slot];
                        return Err(at.error(
                            "E205",
                            format!("cannot move a field of type '{}' out of '{}' because the struct owns its fields as a unit",
                                self.type_name(ty), local.name),
                        ).note(local.at, "the struct binding is declared here")
                         .help("borrow the field or move the whole struct"));
                    }
                    if self.out.locals[p.slot].mode != Mode::Value {
                        return Err(at.error(
                            "E205",
                            format!("cannot move '{}' out of a borrow", self.type_name(ty)),
                        ));
                    }
                    let t = self.temp();
                    self.emit(at, Action::Move(t, p.slot));
                    (Operand::Temp(t), ty)
                } else {
                    (self.load(p, at), ty)
                }
            }
            Value::Logical(op, terms) => (self.logical(at, op, terms)?, Ty::Bool),
            Value::Binary(op @ (Op::Shl | Op::Shr), a, b) => {
                let (x, ty) = self.value(*a)?;
                if !ty.is_integer() {
                    return Err(at.error("E102", "only integers can be shifted"));
                }
                let pos = b.at;
                let count = self.shift_count(*b)?;
                if let (Operand::Literal(l), Operand::Literal(r)) = (x, count) {
                    let n = constants::shift(op, l, r, ty, pos)?;
                    return Ok((Operand::Literal(n), ty));
                }
                (self.compute(pos, op, x, count, ty), ty)
            }
            Value::Binary(op, a, b) => {
                if matches!(op, Op::Eq | Op::Ne) {
                    for e in [&a, &b] {
                        if let Value::Read(Path {
                            name,
                            part: Part::Field(field),
                        }) = &e.kind
                        {
                            let Some(&s)=self.vars.get(name) else{continue};
                            let ty = self.out.locals[s].ty;
                            if ty.record_id().is_none() {
                                continue;
                            }
                            let i = self.table.field(ty, field, e.at)?;
                            let item = self.out.ty(Place::element(s, Operand::Literal(i as i64)));
                            if matches!(item, Ty::Buffer(_) | Ty::Owners(..)) {
                                return Err(e.at.error("E102",format!("field '{field}' of type '{}' cannot be compared with == or !=",self.type_name(item))).help("use a comparable constraint or compare individual elements"));
                            }
                        }
                    }
                }
                let at = if matches!(op, Op::Div | Op::Rem) {
                    b.at
                } else {
                    at
                };
                // Resolve each call once. Its result can be an owned string,
                // a view or a scalar requiring ordinary numeric lowering.
                let (x, y, ty) = if matches!(
                    op,
                    Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Add
                ) && self.text_candidate(&a)
                    && self.text_candidate(&b)
                {
                    let mut temps = Vec::new();
                    let x = self.text_operand(*a, &mut temps)?;
                    if let Argument::Value(v, ty, _) = x {
                        (v, self.expected(*b, ty)?, ty)
                    } else {
                        return self.text_binary(op, x, *b, at, temps);
                    }
                } else if matches!(a.kind, Value::Int(_) | Value::Nil)
                    || (matches!(a.kind, Value::Real(_)) && !matches!(b.kind, Value::Int(_)))
                    || matches!(&a.kind, Value::Read(path) if matches!(self.table.constant(path), Some(c) if c.ty == Ty::INT))
                {
                    let (y, ty) = self.value(*b)?;
                    (self.expected(*a, ty)?, y, ty)
                } else {
                    let (x, ty) = self.value(*a)?;
                    (x, self.expected(*b, ty)?, ty)
                };
                if let Ty::Float(k) = ty {
                    let result = match op {
                        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => Ty::Bool,
                        Op::Add | Op::Sub | Op::Mul | Op::Div => ty,
                        _ => {
                            return Err(at.error("E102", "this operator requires integer operands"))
                        }
                    };
                    if let (Operand::Literal(l), Operand::Literal(r)) = (x, y) {
                        return Ok((Operand::Literal(k.eval(op, l, r, at, true)?), result));
                    }
                    return Ok((self.compute(at, op, x, y, ty), result));
                }
                if !(ty.is_integer()
                    || matches!(
                        ty,
                        Ty::Bool
                            | Ty::Error
                            | Ty::Channel(_)
                            | Ty::Signal
                            | Ty::Location
                            | Ty::Instant
                            | Ty::ReflectType
                    ) && matches!(op, Op::Eq | Op::Ne))
                {
                    if ty == Ty::Bool {
                        if let Some(d) = op.bool_bit_error(at) {
                            return Err(d);
                        }
                    }
                    return Err(at.error("E102", "unsupported operands for binary operator"));
                }
                let result = if !matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
                    ty
                } else {
                    Ty::Bool
                };
                if let (Ty::Number(k), Operand::Literal(l), Operand::Literal(r)) = (result, x, y) {
                    return Ok((Operand::Literal(constants::typed(op, l, r, k, at)?), result));
                }
                (self.compute(at, op, x, y, ty), result)
            }
            Value::Record(name, items) => {
                let ty = self.table.resolve(&Type::Named(name), at)?;
                if ty == Ty::SyncPool {
                    return self.pool_literal(items, at);
                }
                if ty.record_id().is_none() {
                    return Err(
                        at.error("E102", "a struct literal requires a declared struct type")
                    );
                }
                self.record_literal(ty, items, at)?
            }
            Value::Array(size, kind, items) => {
                let n = self.table.dimension(&size)?;
                if items.len() > n {
                    return Err(items[n].at.error(
                        "E104",
                        format!(
                            "{} elements supplied for an array of length {n}",
                            items.len()
                        ),
                    ));
                }
                self.literal(
                    Ty::Array(n, kind),
                    items.into_iter().enumerate().collect(),
                    at,
                )?
            }
            Value::Buffer(kind, items) => self.pack_buffer(kind, items, at, None)?,
            Value::MakeChannel(channel, capacity) => {
                let ty = self.table.resolve(&channel, at)?;
                let Ty::Channel(channel) = ty else { unreachable!() };
                let pos = capacity.as_ref().map_or(at, |e| e.at);
                let n = match capacity {
                    Some(e) => self.wide_integer(*e)?,
                    None => Operand::Literal(0),
                };
                let t = self.temp();
                self.emit(pos, Action::MakeChannel(t, n, channel.message));
                (Operand::Temp(t), ty)
            }
            Value::Receive(channel) => {
                let (t, _, ty) = self.receive(*channel, at)?;
                (Operand::Temp(t), ty)
            }
            Value::MakeMap(spec) => {
                let ty = self.table.resolve(&spec, at)?;
                self.table.require_alloc(at)?;
                let t = self.temp();
                self.emit(
                    at,
                    Action::Make(t, Element::Int, Operand::Literal(0), Operand::Literal(0)),
                );
                (Operand::Temp(t), ty)
            }
            Value::NewOwners(spec, args) => self.new_owners(spec, args, at)?,
            Value::Owners(spec, items) => self.owners_literal(spec, items, at)?,
            Value::Make(kind, args) => {
                self.table.require_alloc(at)?;
                if !(1..=2).contains(&args.len()) {
                    return Err(at.error("E102", "make needs length and optional capacity"));
                }
                let mut args = args.into_iter();
                let len = self.expected(args.next().unwrap(), Ty::INT)?;
                let cap = if let Some(e) = args.next() {
                    self.expected(e, Ty::INT)?
                } else {
                    len
                };
                let t = self.temp();
                self.emit(at, Action::Make(t, kind, len, cap));
                (Operand::Temp(t), Ty::Buffer(kind))
            }
            Value::View(..) | Value::Address(..) => {
                return Err(at.error("E205", "a borrowed view cannot escape as an owned value"))
            }
            Value::Call(None, name, args) if name == "append" => {
                if args.len() < 2 {
                    return Err(at.error("E102", "append needs a buffer and at least one element"));
                }
                let mut args = args.into_iter();
                let owner = args.next().unwrap();
                if let Value::Read(Path {
                    name,
                    part: Part::Whole | Part::Deref,
                }) = &owner.kind
                {
                    if let Some(&slot) = self.vars.get(name) {
                        let local = &self.out.locals[slot];
                        if let Ty::Owners(k, size) = local.ty {
                            if size.is_some() {
                                return Err(at.error("E102", "a fixed array cannot grow"));
                            }
                            if local.mode != Mode::Value {
                                return Err(owner
                                    .at
                                    .error("E205", "cannot append through a borrowed slice"));
                            }
                            return self.append_owners(owner, k, args, at);
                        }
                        if local.mode != Mode::Value && matches!(local.ty, Ty::Buffer(_)) {
                            return Err(owner.at.error("E205", format!("cannot append through borrowed buffer '{name}'"))
                                .note(local.at, "this binding borrows the allocation")
                                .help("finish using the view and append to the owner, or clone the view first"));
                        }
                    }
                }
                // Delay consuming a named owner until its own elements have
                // been evaluated. Preserve evaluation order for computed owners.
                let mut items = vec![];
                let (mut buf, ty) = if let Value::Read(Path {
                    name,
                    part: Part::Whole,
                }) = &owner.kind
                {
                    let bytes = matches!(self.vars.get(name), Some(&slot) if self.out.locals[slot].ty==Ty::Buffer(Element::Byte));
                    for item in args {
                        items.push((item.at, self.element_value(item, bytes)?))
                    }
                    self.value(owner)?
                } else {
                    let value = self.value(owner)?;
                    for item in args {
                        items.push((
                            item.at,
                            self.element_value(item, value.1 == Ty::Buffer(Element::Byte))?,
                        ))
                    }
                    value
                };
                let Ty::Buffer(kind)=ty else{return Err(at.error("E102","append requires an owned buffer"))};
                for (pos, x) in items {
                    let t = self.temp();
                    self.emit(pos, Action::Append(t, kind, buf, x));
                    buf = Operand::Temp(t)
                }
                (buf, ty)
            }

            Value::Call(None, op, args) if op == "len" || op == "cap" => {
                if args.len() != 1 {
                    return Err(at.error("E102", "expected one array or buffer name"));
                }
                self.measure(args.into_iter().next().unwrap(), op == "cap", at)?
            }

            Value::Call(recv, name, args) => self.call(recv, name, args, at)?.value(at)?,
        })
    }
    fn literal(&mut self, ty: Ty, fields: Vec<(usize, Expr)>, at: Span) -> Result<(Operand, Ty)> {
        let s = self.begin_literal(ty, at);
        for (index, e) in fields {
            let p = Place::element(s, Operand::Literal(index as i64));
            let v = self.expected(e, self.out.ty(p))?;
            self.emit(at, Action::Store(p, v));
        }
        Ok((self.finish_literal(s, at), ty))
    }
    fn call(
        &mut self,
        recv: Option<Receiver>,
        name: String,
        args: Vec<Expr>,
        at: Span,
    ) -> Result<CallResult> {
        self.lower_call(recv, name, args, at, CallSite::Direct)
    }

    fn borrow_argument(
        &mut self,
        arg: Expr,
        mode: Mode,
        expected: Option<Ty>,
        auto_receiver: bool,
    ) -> Result<(Argument, Ty)> {
        if self.is_discard(&arg) {
            let name = self.fresh_discard(arg.at)?;
            let local = Expr {
                at: arg.at,
                kind: Value::Read(Path {
                    name,
                    part: Part::Whole,
                }),
            };
            return self.borrow_argument(local, mode, expected, true);
        }
        let write = mode == Mode::Unique;
        let (path, explicit) = match arg.kind {
            Value::View(owner, low, high, Mode::Unique) if write => {
                let (source, kind, descriptor) = self.slice(owner, low, high, mode, arg.at)?;
                let ty = kind.ty();
                if matches!(expected, Some(want) if want != ty) {
                    return Err(arg
                        .at
                        .error("E102", "exclusive view does not match the parameter type"));
                }
                let slot = self.inline_view(source, ty, descriptor, mode, arg.at);
                return Ok((Argument::Borrow(Place::local(slot), true, arg.at), ty));
            }
            Value::Address(p, w) => (p, Some(w)),
            Value::Read(p) if !matches!(p.part, Part::Deref) => (p, None),
            _ => return Err(arg.at.error("E102", "expected an addressable argument")),
        };
        let p = self.place(path, arg.at, true)?;
        self.check_borrow(p, arg.at)?;
        let local = &self.out.locals[p.slot];
        let ty = expected.unwrap_or_else(|| self.out.ty(p));
        if !matches!(ty, Ty::Interface(_)) && self.out.ty(p) != ty {
            return Err(arg.at.error(
                "E102",
                format!(
                    "expected a borrow of '{}', got '{}'",
                    self.type_name(ty),
                    self.type_name(self.out.ty(p))
                ),
            ));
        }
        if explicit.is_some()
            && p.index.is_none()
            && local.mode != Mode::Value
            && !self.direct_captures.contains(&p.slot)
        {
            return Err(arg.at.error("E102", "pass an existing reference directly"));
        }
        if explicit == Some(!write) {
            let msg = if write {
                if p.index.is_none() {
                    format!(
                        "'&{}' is read-only. Pass '&mut {}' for exclusive access",
                        local.name, local.name
                    )
                } else {
                    "use '&mut' to change this element".into()
                }
            } else {
                "expected a shared borrow".into()
            };
            return Err(arg.at.error("E102", msg));
        }
        if write {
            if local.mode == Mode::Shared {
                return Err(arg
                    .at
                    .error("E203", self.shared_write_message(p.slot))
                    .note(local.at, "this binding grants read-only access"));
            }
            let reborrow = local.mode == Mode::Unique
                && p.index.is_none()
                && !self.direct_captures.contains(&p.slot);
            if !auto_receiver && explicit.is_none() && !reborrow {
                let msg = if p.index.is_some() {
                    "pass the element with '&mut' to allow mutation".into()
                } else {
                    format!("pass '&mut {}' to allow mutation", local.name)
                };
                return Err(arg.at.error("E203", msg));
            }
        }
        let p = if let Ty::Interface(id) = ty {
            self.interface(p, id, mode, arg.at)?
        } else {
            p
        };
        Ok((Argument::Borrow(p, write, arg.at), ty))
    }

    fn forwarded_type(&self, parameter: &str) -> Option<&str> {
        let (outer, ty) = self.out.name.rsplit_once('.')?;
        let generic = self.table.generics.get(outer)?;
        (generic.parameter == parameter).then_some(ty)
    }

    fn lower_call(
        &mut self,
        recv: Option<Receiver>,
        mut name: String,
        mut args: Vec<Expr>,
        at: Span,
        site: CallSite,
    ) -> Result<CallResult> {
        let mut recv = recv;
        if recv.is_none() {
            if let Some(handle) = self.pull_handle(&name) {
                return self.invoke_pull(handle, args, at, site);
            }
            if let Some(slot) = self.bound_slot(&name) {
                if !matches!(site, CallSite::Direct) {
                    return Err(at
                        .error("E205", "a bound method requires a synchronous call")
                        .note(self.out.locals[slot].at, "receiver captured here"));
                }
                recv = Some(Receiver::Name(methods::binding(&name)));
                name = self.methods[&slot].selector.clone();
            }
        }
        if let Some(Receiver::Member(path)) = &recv {
            if let Some(&slot) = self.vars.get(&path.0) {
                if path.1 == "L" && self.out.locals[slot].ty == Ty::Cond {
                    return self.cond_locker_method(slot, &name, args, at, site);
                }
            }
        }
        if let Some(Receiver::Name(owner)) = &recv {
            if let Some(&slot) = self.vars.get(owner) {
                match (self.out.locals[slot].ty, name.as_str()) {
                    (Ty::WaitGroup, "Go") => return self.group_go(slot, args, at, site),
                    (Ty::Once, "Do") => return self.once_do(slot, args, at, site),
                    (Ty::SyncMap, "Range") => return self.sync_map_range(slot, args, at, site),
                    _ => (),
                }
            }
        }
        let detached = match site {
            CallSite::Go(start) => Some(start),
            _ => None,
        };
        if recv.is_none() {
            if let Some(&slot) = self.vars.get(&name) {
                if let Ty::OnceFn(id) = self.out.locals[slot].ty {
                    return self.invoke_once(slot, id, args, at, site);
                }
                if self.out.locals[slot].ty == Ty::ContextStop {
                    return self.stop_context_callback(slot, args, at, site);
                }
                if matches!(self.out.locals[slot].ty, Ty::Cancel | Ty::CancelCause) {
                    let action = if self.out.locals[slot].ty == Ty::CancelCause {
                        if args.len() != 1 {
                            return Err(
                                at.error("E102", "a cancellation cause function takes one error")
                            );
                        }
                        "context.cancelCause"
                    } else {
                        if !args.is_empty() {
                            return Err(
                                at.error("E102", "a cancellation function takes no arguments")
                            );
                        }
                        "context.cancel"
                    };
                    if let Some(start) = detached {
                        return Err(start.error(
                            "E303",
                            "call the cancellation function directly or use a named worker",
                        ));
                    }
                    let mut values = vec![Argument::Borrow(Place::local(slot), false, at)];
                    if let Some(arg) = args.pop() {
                        let pos = arg.at;
                        let cause = self.expected(arg, Ty::Error)?;
                        values.push(Argument::Value(cause, Ty::Error, pos));
                    }
                    if let CallSite::Defer = site {
                        self.defer_cancel(slot, action, values, at)?;
                    } else {
                        self.emit(at, Action::Call(vec![], action.into(), values));
                    }
                    return Ok(CallResult::Void);
                }
                if matches!(self.out.locals[slot].ty, Ty::Callback(..)) {
                    if let CallSite::Defer = site {
                        return Err(at.error("E206", "defer requires a named function or method"));
                    }
                    return self.invoke(slot, args, at, detached);
                }
            }
        }
        // Resolve an explicitly forwarded parameter before package lookup,
        // so local and imported calls follow the ordinary constraint checks.
        if let Some((callee, parameter)) = name.split_once('.') {
            if let Some(ty) = self.forwarded_type(parameter) {
                name = format!("{callee}.{ty}");
            }
        }
        let mut chain = None;
        let mut imported_name = None;
        let recv = match recv {
            Some(Receiver::Name(n)) => Some(n),
            Some(Receiver::Member(path)) if self.discard_member(&path.0, &path.1) => {
                Some(self.fresh_discard(at)?)
            }
            Some(Receiver::Member(path)) => {
                let (alias, member) = *path;
                // Only declared package objects may use this form. In
                // particular, a type name cannot replace a method receiver.
                let display = format!("{alias}.{member}.{name}");
                let package = self.table.package(&alias).unwrap_or_default();
                if !matches!(package, "binary" | "base32" | "base64" | "unicode")
                    || self.vars.contains_key(&alias)
                    || !self
                        .table
                        .functions
                        .contains_key(&format!("{package}.{member}.{name}"))
                {
                    return Err(
                        at.error("E101", format!("unknown package member call '{display}'"))
                    );
                }
                imported_name = Some(display);
                name = format!("{member}.{name}");
                Some(alias)
            }
            Some(Receiver::Result(inner)) => {
                let n = self.chained(*inner)?;
                chain = Some(n.clone());
                Some(n)
            }
            None => None,
        };
        let mut method = false;
        let mut byte_writer = false;
        let mut imported_receiver = None;
        let mut test_method = false;
        let mut stop_method = false;
        let mut test_format = false;
        let mut finish_owner = None;
        let mut temporary_strings = Vec::new();
        let mut operands = vec![];
        if let Some((alias, package)) = recv
            .as_ref()
            .and_then(|alias| self.table.packages.get(alias).map(|p| (alias, p)))
        {
            if package == "sync"
                && matches!(
                    name.split('.').next(),
                    Some("OnceFunc" | "OnceValue" | "OnceValues")
                )
            {
                return self.once_function(&name, args, at, site);
            }
            if package == "sync" && name == "NewCond" {
                return self.new_cond(args, at, site);
            }
            if matches!(package.as_str(), "time" | "context") && name == "AfterFunc" {
                return self.after_func(package == "context", args, at, site);
            }
            if package == "reflect" && matches!(name.as_str(), "TypeOf" | "DeepEqual") {
                return self.reflect_call(&name, args, at, site);
            }
            if package == "slices" && name == "Exchange" {
                return self.exchange(args, at, site);
            }
            if package == "cmp" && (name == "Or" || name.starts_with("Or.")) {
                return self.compare_or(&name, args, at, site);
            }
            if package == "errors" && (name == "AsType" || name.starts_with("AsType.")) {
                return self.error_as_type(&name, args, at, site);
            }
            if package == "log"
                && matches!(name.as_str(), "Print" | "Println")
                && self.mixed_print("log", &name, &args)
            {
                return self.logger_print(None, &name, args, at, site);
            }
            if package == "fmt" && self.mixed_print("fmt", &name, &args) {
                return self.print_arguments(&name, args, at, site);
            }
            if package == "iter" && matches!(name.as_str(), "Pull" | "Pull2") {
                return Err(at
                    .error("E205", "bind the iterator functions to two local names")
                    .help(format!("use next, stop := {alias}.{name}(sequence)")));
            }
            if package == "slices" && name == "Sort" && args.len() == 1 {
                let source_type = match &args[0].kind {
                    Value::View(owner, ..) => self.vars.get(owner).map(|s| self.out.locals[*s].ty),
                    _ => self.argument_type(&args[0]),
                };
                let sort = match source_type {
                    Some(Ty::Buffer(Element::Byte)) => Some("slices.sortBytes"),
                    Some(Ty::Owners(crate::OwnedItem::Text, None)) => Some("slices.sortText"),
                    _ => None,
                };
                if let Some(sort) = sort {
                    if !matches!(site, CallSite::Direct) {
                        return Err(at.error(
                            "E205",
                            "sorting byte or string slices requires a synchronous call",
                        ));
                    }
                    let (target, _) =
                        self.borrow_argument(args.remove(0), Mode::Unique, None, false)?;
                    self.emit(at, Action::Call(vec![], sort.into(), vec![target]));
                    return Ok(CallResult::Void);
                }
            }
            if package == "slices"
                && matches!(
                    name.as_str(),
                    "AppendSeq" | "Collect" | "Sorted" | "SortedFunc" | "SortedStableFunc"
                )
            {
                return self.collect_sequence(&name, args, at, site);
            }
            if package == "slices"
                && (name == "Take" || name == "Clone")
                && self.owner_source(&args).is_some()
            {
                return self.owners_operation(&name, args, at, site);
            }
            if package == "maps" && name == "Take" {
                return self.take_entry(args, at, site);
            }
            if package == "maps" && name == "DeleteFunc" {
                return self.delete_matching(args, at, site);
            }
            if package == "maps" && matches!(name.as_str(), "Collect" | "Insert") {
                self.all_entries(&mut args, &name, at)?;
                name = if name == "Collect" { "Clone" } else { "Copy" }.into();
            }
            let symbol = format!("{package}.{name}");
            if package == "jsonv2" {
                imported_name = Some(format!("{alias}.{name}"));
            }
            // Keep private link names out of diagnostics for colliding standard imports.
            if package.starts_with("local.") || package.contains('$') || package == "cmp" {
                let (base, explicit) = name
                    .split_once('.')
                    .map_or((name.as_str(), false), |(base, _)| (base, true));
                let key = format!("{package}.{base}");
                if !self.table.generics.contains_key(&key) {
                    if !self.table.functions.contains_key(&key) {
                        return Err(at
                            .error(
                                "E101",
                                format!("package '{alias}' has no public function '{base}'"),
                            )
                            .help("check the import alias and the function's exported name"));
                    }
                    if explicit {
                        return Err(
                            at.error("E102", format!("'{alias}.{base}' has no type parameter"))
                        );
                    }
                }
                imported_name = Some(format!("{alias}.{base}"));
            }
            name = symbol;
        } else if let Some(n) = recv {
            method = true;
            let slot = self.slot(&n, at)?;
            if self.out.locals[slot].ty == Ty::Logger
                && matches!(name.as_str(), "Print" | "Println")
            {
                return self.logger_print(Some(n), &name, args, at, site);
            }
            let receiver_ty = Some(self.out.locals[slot].ty);
            let test_receiver = if self.table.testing_tb == receiver_ty {
                "testing.TB"
            } else {
                "testing.T"
            };
            let testing = self.table.testing == receiver_ty || self.table.testing_tb == receiver_ty;
            if testing && name == "Cleanup" {
                return self.test_cleanup(slot, args, at, site);
            }
            test_method = testing;
            stop_method = testing
                && matches!(
                    name.as_str(),
                    "FailNow" | "Fatal" | "Fatalf" | "Skip" | "Skipf" | "SkipNow"
                );
            test_format =
                testing && matches!(name.as_str(), "Errorf" | "Fatalf" | "Logf" | "Skipf");
            if test_format {
                if args.is_empty()
                    || matches!(
                        args[0].kind,
                        Value::Spread(_) | Value::Int(_) | Value::Bool(_)
                    )
                {
                    return Err(at.error(
                        "E102",
                        format!("{test_receiver}.{name} needs a format string"),
                    ));
                }
                if let Some(extra) = args
                    .iter()
                    .skip(1)
                    .find(|e| matches!(e.kind, Value::Spread(_)))
                {
                    if args.len() != 2 {
                        return Err(extra.at.error("E102",format!("{test_receiver}.{name} expects a format string and one expanded integer slice")));
                    }
                }
                if matches!(name.as_str(), "Errorf" | "Fatalf") {
                    // Keep the variadic argument pack last in the checked signature.
                    args.splice(
                        ..0,
                        [at.line, at.column].map(|value| Expr {
                            at,
                            kind: Value::Int(value as i64),
                        }),
                    );
                }
            }
            if testing && name == "Helper" {
                self.table.track_helpers.set(true);
            }
            if testing
                && matches!(
                    name.as_str(),
                    "Attr" | "Check" | "Fail" | "Error" | "FailNow" | "Fatal"
                )
            {
                let count = match name.as_str() {
                    "Fail" | "FailNow" => 0,
                    "Attr" => 2,
                    _ => 1,
                };
                if args.len() != count {
                    return Err(at.error(
                        "E102",
                        format!(
                            "{test_receiver}.{name} expects {count} argument(s), got {}",
                            args.len()
                        ),
                    ));
                }
                for value in [at.line, at.column] {
                    args.push(Expr {
                        at,
                        kind: Value::Int(value as i64),
                    });
                }
            }
            let local = &self.out.locals[slot];
            let (base, argument) = name
                .split_once('.')
                .map_or((name.as_str(), None), |(base, kind)| (base, Some(kind)));
            let symbol = self.table.callable_method(local.ty, base, at)?;
            if let Ty::Interface(id) = local.ty {
                byte_writer = self.table.interfaces[id].name == "io.ByteWriter";
            }
            let generic = self.table.generics.contains_key(&symbol);
            if generic || symbol.starts_with("method.") {
                imported_name = Some(format!("{n}.{base}"));
            }
            if generic && matches!(local.ty.record_id(), Some(id) if id < self.table.record_base) {
                imported_receiver = Some(local.at);
            }
            name = match argument {
                Some(kind) if generic => format!("{symbol}.{kind}"),
                Some(_) => {
                    return Err(at.error("E102", format!("method '{base}' has no type parameter")))
                }
                None => symbol,
            };
            if self.table.cleanup_methods.contains_key(&name) {
                let receiver = &self.out.locals[slot];
                if receiver.mode != Mode::Value {
                    return Err(at
                        .error(
                            "E206",
                            format!("cannot run cleanup through the borrowed receiver '{n}'"),
                        )
                        .note(receiver.at, "this binding only borrows the owner")
                        .help("call the cleanup method on the owned value"));
                }
                self.available(slot, at)?;
                finish_owner = Some((slot, receiver.ty));
            }
            args.insert(
                0,
                Expr {
                    at,
                    kind: Value::Read(Path {
                        name: n,
                        part: Part::Whole,
                    }),
                },
            )
        }
        if matches!(
            (name.as_str(), args.len()),
            ("atomic.Value.Store" | "atomic.Value.Swap", 2) | ("atomic.Value.CompareAndSwap", 3)
        ) {
            let new = args.last().unwrap();
            if matches!(new.kind, Value::Nil) {
                return Err(new
                    .at
                    .error("E102", format!("{name} cannot store nil"))
                    .help(
                        "store an integer or compare an empty cell with CompareAndSwap(nil, value)",
                    ));
            }
        }
        // Only the expected operand can be nil. Leave the receiver and new
        // value in the ordinary argument and lifetime checks.
        if name == "atomic.Value.CompareAndSwap"
            && args.len() == 3
            && matches!(args[1].kind, Value::Nil)
        {
            name = "internal.atomicValueInit".into();
            args.remove(1);
        }
        // A nil Pool.Put is a no-op, but its receiver still needs normal
        // borrow checking. Pass the zero buffer only for this selector.
        if name == "sync.Pool.Put" && args.len() == 2 && matches!(args[1].kind, Value::Nil) {
            args[1].kind = Value::Buffer(Element::Byte, vec![]);
        }
        // Only the actual bufio selectors carry split behavior. Never accept
        // user-supplied mode numbers or fields on a shadowing local.
        if name == "bufio.Scanner.Split" && args.len() == 2 {
            let mode = match &args[1].kind {
                Value::Read(Path {
                    name: alias,
                    part: Part::Field(member),
                }) if self.table.package(alias) == Some("bufio")
                    && !self.vars.contains_key(alias) =>
                {
                    match member.as_str() {
                        "ScanLines" => Some(0),
                        "ScanBytes" => Some(1),
                        "ScanRunes" => Some(2),
                        "ScanWords" => Some(3),
                        _ => None,
                    }
                }
                _ => None,
            };
            args[1].kind = Value::Int(mode.ok_or_else(|| {
                args[1]
                    .at
                    .error("E102", "Scanner.Split expects a bufio split function")
                    .help(
                        "pass bufio.ScanLines, bufio.ScanBytes, bufio.ScanRunes or bufio.ScanWords",
                    )
            })?);
        }
        // Resolve Go's two predefined case tables to their checked rune
        // methods. They cannot be forged by passing a number or a callback.
        if let Some((
            "strings" | "bytes",
            op @ ("ToUpperSpecial" | "ToLowerSpecial" | "ToTitleSpecial"),
        )) = name.split_once('.')
        {
            if args.len() == 2 {
                let method = op.strip_suffix("Special").unwrap();
                let arg = &mut args[0];
                match &mut arg.kind {
                    Value::Read(Path {
                        name: alias,
                        part: Part::Field(table),
                    }) if self.table.package(alias) == Some("unicode")
                        && !self.vars.contains_key(alias)
                        && matches!(table.as_str(), "TurkishCase" | "AzeriCase") =>
                    {
                        table.push('.');
                        table.push_str(method);
                    }
                    _ => {
                        return Err(arg
                            .at
                            .error(
                                "E102",
                                format!("'{name}' expects a Unicode special case table"),
                            )
                            .help("pass unicode.TurkishCase or unicode.AzeriCase"))
                    }
                }
            }
        }
        if matches!(
            name.as_str(),
            "base32.NewEncoder" | "base32.NewDecoder" | "base64.NewEncoder" | "base64.NewDecoder"
        ) && args.len() == 2
        {
            let package = name.split_once('.').unwrap().0;
            let alphabet = match &args[0].kind {
                Value::Read(Path {
                    name,
                    part: Part::Field(member),
                }) if self.table.package(name) == Some(package)
                    && !self.vars.contains_key(name) =>
                {
                    match (package, member.as_str()) {
                        (_, "StdEncoding") => Some(0),
                        ("base32", "HexEncoding") | ("base64", "URLEncoding") => Some(1),
                        ("base64", "RawStdEncoding") => Some(2),
                        ("base64", "RawURLEncoding") => Some(3),
                        _ => None,
                    }
                }
                _ => None,
            };
            args[0].kind = Value::Int(alphabet.ok_or_else(|| {
                args[0]
                    .at
                    .error("E102", format!("'{name}' expects a {package} encoding"))
                    .help(format!("pass an encoding such as {package}.StdEncoding"))
            })?);
        }
        if matches!(
            name.as_str(),
            "io.NopCloser" | "ioutil.NopCloser" | "bufio.NewReader" | "bufio.NewReaderSize"
        ) {
            // Never infer this capability from a package name. Check the
            // receiver and the complete signature before projecting a slot.
            let forwards = args
                .first()
                .and_then(|arg| self.argument_type(arg))
                .map(|ty| self.table.has_writer_to(ty, at))
                .unwrap_or(false);
            name = match (name.as_str(), forwards) {
                ("bufio.NewReader", true) => "internal.bufferDirect".into(),
                ("bufio.NewReaderSize", true) => "internal.bufferDirectSize".into(),
                ("io.NopCloser" | "ioutil.NopCloser", true) => "internal.nopWithWriterTo".into(),
                ("ioutil.NopCloser", false) => "io.NopCloser".into(),
                _ => name,
            };
        }
        // Inspect static endpoint types before evaluating arguments. Go 1.0.1
        // tries ReaderFrom before WriterTo. Keep dst before src even for WriteTo.
        if args.len() == 2 {
            if name == "io.WriteString" {
                if let Some(symbol) = self
                    .argument_type(&args[0])
                    .and_then(|ty| self.table.direct_string_writer(ty, at))
                {
                    name = symbol;
                }
            }
            let op = match name.as_str() {
                "io.WriteString" => match self.argument_type(&args[0]) {
                    Some(Ty::Writer) => Some("http.writeString"),
                    Some(Ty::DiscardWriter) => Some("internal.discard.WriteString"),
                    Some(Ty::BufferedWriter) => Some("bufio.Writer.WriteString"),
                    Some(Ty::ByteBuffer) => Some("bytes.Buffer.WriteString"),
                    _ => None,
                },
                "io.Copy" if self.argument_type(&args[1]) == Some(Ty::NopReader(true)) => {
                    Some("internal.nopCopy")
                }
                "io.Copy" if self.argument_type(&args[1]) == Some(Ty::BufferedReader) => {
                    Some("internal.bufferCopy")
                }
                "io.Copy" if self.argument_type(&args[0]) == Some(Ty::ByteBuffer) => {
                    Some("bytes.Buffer.ReadFrom")
                }
                "io.Copy" if self.argument_type(&args[1]) == Some(Ty::ByteBuffer) => {
                    Some("bytes.copyViaWriteTo")
                }
                "io.Copy" if self.argument_type(&args[0]) == Some(Ty::BufferedWriter) => {
                    Some("bufio.Writer.ReadFrom")
                }
                "io.Copy" if self.argument_type(&args[0]) == Some(Ty::DiscardWriter) => {
                    Some("internal.discard.ReadFrom")
                }
                _ => None,
            };
            if let Some(op) = op {
                name = op.into();
            }
        }
        if name == "io.CopyN"
            && args.len() == 3
            && self.argument_type(&args[0]) == Some(Ty::ByteBuffer)
        {
            name = "bytes.copyN".into();
        }
        if name == "http.ServeMux.Handle" {
            args = http::file_mount(self.table, args, at)?;
        }
        if name == "sql.OpenTest" && args.len() == 2 {
            name.push_str(".exec");
        }
        let adapter = if matches!(name.as_str(), "gob.Encoder.Encode" | "gob.Decoder.Decode") {
            Some(self.gob_adapter(&mut name, &args, at)?)
        } else if matches!(name.as_str(), "io.MultiReader" | "io.MultiWriter") {
            let (interface, result) = if name == "io.MultiReader" {
                (Ty::READER, Ty::MultiReader)
            } else {
                (Ty::IO_WRITER, Ty::MultiWriter)
            };
            Some(Signature {
                args: vec![(Mode::Unique, interface); args.len()],
                ret: vec![result],
            })
        } else if name == "errors.As" && args.len() == 2 {
            // Inspect the target without evaluating either argument. The normal
            // signature checks below still require a unique loan of the target.
            match self.argument_type(&args[1]) {
                Some(ty @ Ty::CorruptInput(codec)) => {
                    name = format!("errors.As.{}", codec.package());
                    Some(Signature {
                        args: vec![(Mode::Value, Ty::Error), (Mode::Unique, ty)],
                        ret: vec![Ty::Bool],
                    })
                }
                _ => None,
            }
        } else {
            self.json_adapter(&mut name, imported_name.as_deref(), &args, at)?
        };
        let mut pending_callbacks = Vec::new();
        let generic = self.table.generics.get(&name);
        if let Some(Generic {
            inference: Inference::Scalar { prefix, mode },
            ..
        }) = generic
        {
            let mode = *mode;
            let index = prefix.len();
            if args.len() <= index {
                return Err(at.error(
                    "E102",
                    format!(
                        "type inference needs argument {}",
                        index + 1 - usize::from(method)
                    ),
                ));
            }
            // Evaluate values and compute addresses once, in source order.
            // Resolving a code pointer has no runtime effects and can wait
            // for the selected scalar width.
            for (i, (arg, param)) in args.drain(..index).zip(prefix).enumerate() {
                let Some((mode, ty)) = *param else {
                    pending_callbacks.push((i, arg));
                    continue;
                };
                operands.push(if matches!(ty, Ty::Callback(..)) {
                    self.callback_argument(arg, ty)?
                } else if mode == Mode::Value {
                    let pos = arg.at;
                    Argument::Value(self.expected(arg, ty)?, ty, pos)
                } else {
                    self.borrow_argument(arg, mode, Some(ty), method && i == 0)?
                        .0
                });
            }
            let inferred = args.remove(0);
            let pos = inferred.at;
            let (argument, ty) = if mode == Mode::Value {
                let (value, ty) = self.value(inferred)?;
                (Argument::Value(value, ty, pos), ty)
            } else {
                self.borrow_argument(inferred, mode, None, false)?
            };
            let kind = match ty {
                Ty::Number(k) => k.name(),
                Ty::Bool => "bool",
                _ => return Err(pos.error("E102", "generic instances require scalar arguments")),
            };
            name = format!("{name}.{kind}");
            operands.push(argument);
        } else if let Some(generic) = generic {
            let display = imported_name.as_deref().unwrap_or(&name);
            let kind = self.infer_callbacks(generic, &name, display, &args, at)?;
            name = format!("{name}.{kind}");
        }
        if let Some((base, kind)) = name.rsplit_once('.') {
            if let Some(generic) = self.table.generics.get(base) {
                if !generic.types.contains(&kind) {
                    let allowed = generic.types.join(" | ");
                    let base = imported_name.as_deref().unwrap_or(base);
                    return Err(at
                        .error(
                            "E102",
                            format!("'{kind}' violates the type constraint of '{base}'"),
                        )
                        .note(
                            imported_receiver.unwrap_or(generic.at),
                            format!("allowed types are {allowed}"),
                        )
                        .help("use a value and type argument from the declared type set"));
                }
            }
        }
        if name == "main" {
            return Err(at.error("E102", "main is the entry point"));
        }
        let sig = if let Some(sig) = adapter {
            sig
        } else if let Some(sig) = self.table.functions.get(&name) {
            if name.starts_with("maps.") {
                self.map_signature(sig.clone(), &args)
            } else {
                sig.clone()
            }
        } else if name == "copy"
            && !self.vars.contains_key(&name)
            && !self.table.types.contains_key(&name)
            && !self.table.constants.contains_key(&name)
            && !self.table.packages.contains_key(&name)
        {
            // A predeclared function can be shadowed. Infer the element type
            // once from the destination, then check the source as a shared input.
            self.table.require_alloc(at)?;
            if args.len() != 2 {
                return Err(at.error("E102", "'copy' expects 2 arguments"));
            }
            let dst = args.remove(0);
            let pos = dst.at;
            let (operand, ty) = self.borrow_argument(dst, Mode::Unique, None, false)?;
            name = match ty {
                Ty::Buffer(Element::Int) => "internal.copyInt",
                Ty::Buffer(Element::Byte) => "internal.copyByte",
                _ => return Err(pos.error("E102", "copy destination must be []int or []byte")),
            }
            .into();
            let (source, src_ty) = self.copy_source(args.remove(0), ty, &mut temporary_strings)?;
            operands.extend([operand, source]);
            Signature {
                args: vec![(Mode::Unique, ty), (Mode::Shared, src_ty)],
                ret: vec![Ty::INT],
            }
        } else {
            let display = imported_name.as_deref().unwrap_or(&name);
            return Err(at.error("E101", format!("unknown function '{display}'")));
        };
        if !pending_callbacks.is_empty() {
            // Merge in one pass, even with several interleaved callbacks.
            let mut ready = std::mem::take(&mut operands).into_iter();
            for (i, arg) in pending_callbacks {
                operands.extend(ready.by_ref().take(i - operands.len()));
                operands.push(self.callback_argument(arg, sig.args[i].1)?);
            }
            operands.extend(ready);
        }
        // Adapt ascompatte in go1.0.1 src/cmd/gc/walk.c. A single
        // expanded slice moves directly. Pack other arguments only when
        // their turn comes, after evaluating the fixed parameters.
        let mut convert_sql = false;
        if test_format || self.table.variadic.contains(&name) {
            let fixed = sig.args.len() - 1;
            let display = imported_name.as_deref().unwrap_or(&name);
            if let Some(Expr {
                kind: Value::Spread(_),
                at: pos,
            }) = args.last()
            {
                if args.len() != fixed + 1 {
                    return Err(pos.error(
                        "E102",
                        format!(
                            "'{display}' expects {fixed} fixed arguments and one expanded slice"
                        ),
                    ));
                }
                let Some(Expr {kind:Value::Spread(arg), ..}) = args.pop() else { unreachable!() };
                args.push(*arg);
            } else {
                if args.len() < fixed {
                    return Err(at.error(
                        "E102",
                        format!("'{display}' expects at least {fixed} arguments"),
                    ));
                }
                if name == "strings.NewReplacer" && args.len() % 2 != 0 {
                    return Err(at
                        .error(
                            "E102",
                            "strings.NewReplacer needs an even number of arguments",
                        )
                        .help("supply a replacement after each search string"));
                }
                convert_sql = name == "sql.DB.Exec";
                let items = args.split_off(fixed);
                args.push(Expr {
                    at,
                    kind: match sig.args[fixed].1 {
                        Ty::Buffer(kind) => Value::Buffer(kind, items),
                        Ty::Owners(crate::OwnedItem::Text, None) => Value::Owners(
                            Type::Owners(None, Box::new(Type::Named("string".into()))),
                            items,
                        ),
                        Ty::Owners(crate::OwnedItem::Buffer(kind), None) => {
                            Value::Owners(Type::Owners(None, Box::new(Type::Buffer(kind))), items)
                        }
                        _ => unreachable!("variadic declarations require a supported slice"),
                    },
                });
            }
        }
        if args.len() + operands.len() != sig.args.len() {
            let name = imported_name.as_deref().unwrap_or(&name);
            return Err(at.error(
                "E102",
                format!(
                    "'{name}' expects {} arguments",
                    sig.args.len() - usize::from(method)
                ),
            ));
        }
        let lends_text = sig.ret == [Ty::View(ViewKind::Text)] || sig.ret == [Ty::StringReader];
        let receiver_pending = method && operands.is_empty();
        let rest = sig.args.into_iter().skip(operands.len());
        for (i, (arg, (mode, ty))) in args.into_iter().zip(rest).enumerate() {
            let arg = self.table.resolve_text(arg);
            if let Value::Address(
                Path {
                    name: owner,
                    part: Part::Raw { write, offset },
                },
                _,
            ) = &arg.kind
            {
                if !matches!(site, CallSite::Direct) || !self.table.c_imports.contains(&name) {
                    return Err(arg
                        .at
                        .error("E205", "a raw address requires a direct C import")
                        .help(
                            "use an ordinary borrow for Gown calls and never defer a raw address",
                        ));
                }
                let slot = self.slot(owner, arg.at)?;
                let p = self.raw_place(slot, *write, *offset, arg.at)?;
                if mode == Mode::Value || ty != self.out.ty(p) || *write != (mode == Mode::Unique) {
                    return Err(arg
                        .at
                        .error("E301", "raw address does not match the C parameter")
                        .help(
                            "match the exact integer type and declared read or write permission",
                        ));
                }
                operands.push(Argument::Borrow(p, *write, arg.at));
                continue;
            }
            // Only the optional target arguments accept nil. All non-nil
            // operands still pass through the ordinary borrow checker.
            if matches!(arg.kind, Value::Nil)
                && ty == Ty::Atomic(crate::atomic::Atomic::Int64)
                && matches!(
                    name.as_str(),
                    "atomic.Pointer.Store"
                        | "atomic.Pointer.Swap"
                        | "atomic.Pointer.CompareAndSwap"
                        | "atomic.StorePointer"
                        | "atomic.SwapPointer"
                        | "atomic.CompareAndSwapPointer"
                )
            {
                operands.push(Argument::Value(Operand::Nil, ty, arg.at));
                continue;
            }
            if name == "sql.DB.Exec" && mode == Mode::Value && ty == Ty::Buffer(Element::Int) {
                let pos = arg.at;
                let mut failure = Operand::Nil;
                let values = if convert_sql {
                    let Value::Buffer(kind, items) = arg.kind else { unreachable!() };
                    self.pack_buffer(kind, items, pos, Some(&mut failure))?.0
                } else {
                    self.expected(arg, ty)?
                };
                operands.push(Argument::Value(values, ty, pos));
                operands.push(Argument::Value(failure, Ty::Error, pos));
                continue;
            }
            if matches!(
                ty,
                Ty::Handler | Ty::Driver | Ty::ExecDriver | Ty::Callback(..)
            ) {
                operands.push(self.callback_argument(arg, ty)?);
                continue;
            }
            if matches!(ty, Ty::RoutePattern | Ty::HeaderName) {
                operands.push(services::literal(arg, ty)?);
                continue;
            }
            if (mode, ty) == (Mode::Shared, Ty::String) {
                operands.push(self.text_parameter(
                    arg,
                    lends_text,
                    receiver_pending && i == 0,
                    &mut temporary_strings,
                )?);
                continue;
            }
            if ty == Ty::TextLiteral {
                let Value::Text(text)=arg.kind else{return Err(arg.at.error("E102","expected a text literal"))};
                if name == "log.SetPrefix" {
                    operands.push(Argument::StaticString(text));
                    continue;
                }
                let text = if name == "fmt.Errorf" {
                    text.strip_suffix("%w")
                        .filter(|prefix| !prefix.contains('%'))
                        .ok_or_else(|| {
                            arg.at.error(
                                "E102",
                                "fmt.Errorf requires a literal prefix followed by one %w",
                            )
                        })?
                        .to_owned()
                } else {
                    text
                };
                operands.push(Argument::Text(text));
                continue;
            }
            if mode == Mode::Value {
                let pos = arg.at;
                let value = if detached.is_some() {
                    self.transfer_value(arg, ty)?
                } else {
                    self.expected(arg, ty)?
                };
                operands.push(Argument::Value(value, ty, pos));
                continue;
            }
            if mode == Mode::Shared && matches!(arg.kind, Value::Call(..) | Value::View(..)) {
                operands.push(self.view_argument(arg, ty)?);
                continue;
            }
            let (operand, _) =
                self.borrow_argument(arg, mode, Some(ty), receiver_pending && i == 0)?;
            operands.push(operand);
        }
        if !self.methods.is_empty() {
            name = self.method_adapter(name, &operands, method, &site, at)?;
        }
        // The bundled signatures use int because indexing also yields an
        // int. Check the byte before searching or invoking a writer.
        if byte_writer
            || matches!(
                name.as_str(),
                "os.IsPathSeparator"
                    | "bufio.Writer.WriteByte"
                    | "bufio.Reader.ReadSlice"
                    | "bufio.Reader.ReadBytes"
                    | "bufio.Reader.ReadString"
            )
            || ByteSearch::resolve(&name).is_some()
        {
            if let Some(Argument::Value(needle, Ty::INT, pos)) = operands.last() {
                self.emit(*pos, Action::CheckByte(*needle));
            }
        }
        // Check a known zero seed at the caller's argument. Nominal types
        // distinguish the bundled method from a user's own SetSeed.
        let seed = match (name.as_str(), operands.as_slice()) {
            ("maphash.Bytes" | "maphash.String", [s, _]) => Some(s),
            (_, [Argument::Borrow(h, ..), s])
                if method
                    && name.ends_with(".SetSeed")
                    && self.table.types.get("maphash.Hash") == Some(&self.out.ty(*h)) =>
            {
                Some(s)
            }
            _ => None,
        };
        if let Some(Argument::Borrow(p, false, pos)) = seed {
            if p.index.is_none() && self.table.types.get("maphash.Seed") == Some(&self.out.ty(*p)) {
                let initial = self.load(Place::element(p.slot, Operand::Literal(0)), *pos);
                self.emit(
                    *pos,
                    Action::Call(
                        vec![],
                        "internal.maphash.checkSeed".into(),
                        vec![Argument::Value(initial, Integer::Uint64.ty(), *pos)],
                    ),
                );
            }
        }
        if let Some(start) = detached {
            let transferable = Ty::worker_value;
            let supported = self.table.options.profile == Profile::Std
                && self.table.workers.contains(&name)
                && sig.ret.iter().all(transferable)
                && operands
                    .iter()
                    .all(|arg| matches!(arg, Argument::Value(_, t, _) if transferable(t)));
            if supported {
                let values = operands
                    .into_iter()
                    .map(|arg| match arg {
                        Argument::Value(x, t, _) => (x, t),
                        _ => unreachable!(),
                    })
                    .collect();
                if name.starts_with("literal.") {
                    self.launch_literal(name, values, start, None)?;
                } else {
                    self.emit(start, Action::Launch(name, values));
                }
            } else {
                // Give the borrow checker the original arguments so it can
                // point out the exact loan before a general task diagnostic.
                self.emit(start, Action::Detached(name, operands));
            }
            return Ok(CallResult::Void);
        }
        if stop_method {
            self.table.test_stops.borrow_mut().insert(name.clone());
        }
        if let CallSite::Defer = site {
            if !temporary_strings.is_empty() || chain.is_some() || finish_owner.is_some() {
                return Err(at.error(
                    "E206",
                    "bind the deferred receiver and borrowed inputs to locals first",
                ));
            }
            self.defer_call(name, operands, &sig.ret, at)?;
            return Ok(CallResult::Void);
        }
        let dest = sig
            .ret
            .iter()
            .map(|&ty| (self.temp(), ty))
            .collect::<Vec<_>>();
        let result = match dest.as_slice() {
            &[(t, Ty::Header)] => {
                let [Argument::Borrow(p,true,_)] = operands.as_slice() else {
                    return Err(at.error("E205", "a header requires a single exclusive writer"));
                };
                CallResult::Header(*p, t)
            }
            &[(
                t,
                kind @ (Ty::BytesReader
                | Ty::StringReader
                | Ty::SectionReader
                | Ty::OffsetWriter
                | Ty::StreamReader
                | Ty::NopReader(_)
                | Ty::Scanner
                | Ty::Logger
                | Ty::BufferedReader
                | Ty::BufferedWriter
                | Ty::CsvReader
                | Ty::CsvWriter
                | Ty::TabWriter
                | Ty::Bzip2Reader
                | Ty::TarReader
                | Ty::TarWriter
                | Ty::ZipWriter
                | Ty::LzwReader
                | Ty::FlateReader(_)
                | Ty::FlateWriter(_)
                | Ty::LzwWriter
                | Ty::GobEncoder
                | Ty::GobDecoder
                | Ty::HexDumper
                | Ty::CodecReader(_)
                | Ty::CodecWriter(_)
                | Ty::MultiReader
                | Ty::MultiWriter),
            )] => {
                // The checked signatures identify every borrowed endpoint.
                // A flate reader copies the dictionary during construction.
                // Only its first argument is retained by the returned handle.
                let retained = if matches!(kind, Ty::FlateReader(_)) {
                    &operands[..1]
                } else {
                    &operands[..]
                };
                let streams: Vec<_> = retained
                    .iter()
                    .filter_map(|arg| match arg {
                        Argument::Borrow(place, ..) => Some(*place),
                        _ => None,
                    })
                    .collect();
                if streams.is_empty() && !matches!(kind, Ty::MultiReader | Ty::MultiWriter) {
                    return Err(at.error("E205", "a reader or writer requires a borrowed source"));
                }
                CallResult::StreamBorrow(kind, streams, t)
            }
            &[(descriptor, Ty::View(kind))] => {
                let mut inputs = operands.iter().filter_map(|a| match a {
                    Argument::Borrow(p, ..) => Some(*p),
                    _ => None,
                });
                let source = inputs
                    .next()
                    .ok_or_else(|| at.error("E205", "a returned view needs one borrowed input"))?;
                if inputs.next().is_some() {
                    return Err(at.error("E205", "ambiguous borrowed result origin"));
                }
                CallResult::View {
                    source,
                    kind,
                    descriptor,
                }
            }
            &[(t, ty)] => CallResult::Value(Operand::Temp(t), ty),
            [] => CallResult::Void,
            many
            @ [(_, Ty::View(_) | Ty::ZipEntry | Ty::FlateWriter(_) | Ty::FlateReader(_)), ..] => {
                let Some(Argument::Borrow(source, _, _)) = operands.first() else {
                    return Err(at.error("E205", "a borrowed result needs a receiver"));
                };
                CallResult::BorrowedMany {
                    source: *source,
                    values: many.to_vec(),
                }
            }
            many => CallResult::Many(many.to_vec()),
        };
        let states = if (!test_method || stop_method) && dest.is_empty() {
            self.test_states(&operands)
        } else {
            Vec::new()
        };
        self.emit(at, Action::Call(dest, name, operands));
        if let Some((slot, ty)) = finish_owner {
            // The shared method saw all live fields. Consume even on failure,
            // then release the fields without calling the method again.
            let old = self.temp();
            self.emit(at, Action::Move(old, slot));
            self.emit(at, Action::ReleaseFields(old, ty));
        }
        if let Some(binding) = chain {
            // The receiver is either a reborrow or a row consumed by Scan.
            // It has no outstanding cleanup obligation at a later block exit.
            self.vars.remove(&binding);
        }
        for p in temporary_strings.into_iter().rev() {
            self.emit(at, Action::Release(p));
        }
        for (state, interface) in states {
            self.return_if_stopped(state, interface, at);
        }
        Ok(result)
    }
}
