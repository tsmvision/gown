//! Gown's source compiler. Every public code generation path checks loans first.
#![forbid(unsafe_code)]
mod atomic;
mod borrowck;
pub mod embed;
mod float;
mod frontend;
use float::Float;
pub use frontend::format_files;
mod header;
mod integer;
use integer::Integer;
mod llvm;
mod maps;
mod mir;
mod sema;
mod stdlib;
pub use stdlib::{standard_packages, StandardSource};
mod testing;
mod unicode;
pub use testing::{check_tests, emit_test, emit_test_with_flags, test_cases, TestCase, TestFlags};

use std::fmt;

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Present for errors in a bundled source, independent of loader indices.
    pub standard: Option<&'static StandardSource>,
    pub span: Span,
    pub code: &'static str,
    pub message: String,
    pub related: Vec<(Span, String)>,
    pub help: Option<Box<str>>,
}
impl Diagnostic {
    fn note(mut self, at: Span, message: impl Into<String>) -> Self {
        self.related.push((at, message.into()));
        self
    }

    fn help(mut self, message: impl Into<Box<str>>) -> Self {
        self.help = Some(message.into());
        self
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.span.line, self.span.column, self.code, self.message
        )
    }
}
impl std::error::Error for Diagnostic {}
impl Span {
    fn error(self, code: &'static str, msg: impl Into<String>) -> Diagnostic {
        Diagnostic {
            standard: None,
            span: self,
            code,
            message: msg.into(),
            related: Vec::new(),
            help: None,
        }
    }
}
type Result<T> = std::result::Result<T, Diagnostic>;

// Framed streams share the checked DEFLATE workspace and loan rules.
// Each framing still has its own nominal reader and writer methods.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Framing {
    Raw,
    Zlib,
    Gzip,
}

impl Framing {
    pub(crate) fn package(self) -> &'static str {
        match self {
            Self::Raw => "flate",
            Self::Zlib => "zlib",
            Self::Gzip => "gzip",
        }
    }

    fn reader(self) -> &'static str {
        match self {
            Self::Raw => "flate.decompressor",
            Self::Zlib => "zlib.reader",
            Self::Gzip => "gzip.Reader",
        }
    }

    fn writer(self) -> &'static str {
        match self {
            Self::Raw => "flate.Writer",
            Self::Zlib => "zlib.Writer",
            Self::Gzip => "gzip.Writer",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ty {
    Number(Integer),
    Float(Float),
    Bool,
    Record(usize, Integer), // nominal type ID and widest field for alignment
    OwnedRecord(usize, RecordLayout),
    Array(usize, Integer),
    Owners(OwnedItem, Option<usize>),
    Buffer(Element),
    ByteBuffer,
    File,
    Conn,
    Listener,
    Interface(usize),
    Scanner,
    Logger,
    BufferedReader,
    BufferedWriter,
    CsvReader,
    CsvWriter,
    TabWriter,
    LzwWriter,
    Bzip2Reader,
    TarReader,
    TarWriter,
    ZipWriter,
    ZipEntry,
    LzwReader,
    FlateReader(Framing),
    FlateWriter(Framing),
    GobEncoder,
    GobDecoder,
    HexDumper,
    CodecWriter(Codec),
    CodecReader(Codec),
    StreamReader,
    // A projected reader plus an optional WriteTo entry.
    NopReader(bool),
    MultiReader,
    MultiWriter,
    SectionReader,
    OffsetWriter,
    DiscardWriter,
    BytesReader,
    StringReader,
    Mux,
    Server,
    Writer,
    Request,
    Header,
    Handler,
    Callback(Callback),
    Context,
    Cancel,
    CancelCause,
    ContextStop,
    Timer,
    Ticker,
    WaitGroup,
    // Internal last-release guard for one WaitGroup.Go invocation.
    GroupTicket,
    Mutex,
    RwMutex,
    Once,
    Cond,
    CondLocker,
    SyncMap,
    SyncPool,
    Atomic(atomic::Atomic),
    // Local callable with an interned, copyable result signature.
    OnceFn(usize),
    ReadLocker,
    Signal,
    Location,
    Instant,
    Database,
    Driver,
    ExecDriver,
    SqlResult,
    Row,
    RoutePattern,
    HeaderName,
    Map(maps::Map),
    Channel(Channel),
    String,
    View(ViewKind), // Borrowed result. Locals use the underlying type and Mode.
    TextLiteral,
    ReflectType,
    DecodeError,
    CorruptInput(Codec),
    Error,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Codec {
    Ascii85,
    Base32,
    Base64,
    Bzip2,
    Flate,
    Hex,
}

impl Codec {
    pub(crate) fn error_name(self) -> &'static str {
        match self {
            Self::Hex => "hex.InvalidByteError",
            Self::Ascii85 => "ascii85.CorruptInputError",
            Self::Base32 => "base32.CorruptInputError",
            Self::Base64 => "base64.CorruptInputError",
            Self::Bzip2 => "bzip2.StructuralError",
            Self::Flate => "flate.CorruptInputError",
        }
    }

    pub(crate) fn package(self) -> &'static str {
        match self {
            Self::Ascii85 => "ascii85",
            Self::Base32 => "base32",
            Self::Base64 => "base64",
            Self::Bzip2 => "bzip2",
            Self::Flate => "flate",
            Self::Hex => "hex",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordLayout {
    pub(crate) integers: usize,
    pub(crate) descriptors: usize,
    pub(crate) files: usize,
    pub(crate) nested: usize,
    pub(crate) custom_drop: bool,
}

impl RecordLayout {
    // Keep field projections and the backend's grouped layout in sync.
    pub(crate) fn field(self, index: usize) -> (usize, usize) {
        if index < self.integers {
            (0, index)
        } else if index < self.integers + self.descriptors {
            (1, index - self.integers)
        } else if index < self.integers + self.descriptors + self.files {
            (2, index - self.integers - self.descriptors)
        } else {
            let i = index - self.integers - self.descriptors - self.files;
            debug_assert!(i < self.nested);
            (3, i)
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum OwnedItem {
    Text,
    StringSlice,
    ByteSlices,
    Buffer(Element),
    Record(usize, RecordLayout),
}
impl OwnedItem {
    // Allocation profiles use the 64-bit desktop layout. The LLVM
    // allocation independently checks the target's actual stride.
    pub(crate) fn max_capacity(self, fields: &[mir::RecordInfo]) -> i64 {
        let words = match self {
            Self::Text | Self::StringSlice | Self::ByteSlices | Self::Buffer(_) => 3,
            Self::Record(id, _) => fields[id].words,
        };
        i64::MAX / (8 * words as i64)
    }
    pub(crate) fn ty(self) -> Ty {
        match self {
            Self::Text => Ty::String,
            Self::StringSlice => Ty::Owners(Self::Text, None),
            Self::ByteSlices => Ty::Owners(Self::Buffer(Element::Byte), None),
            Self::Buffer(k) => Ty::Buffer(k),
            Self::Record(id, layout) => Ty::OwnedRecord(id, layout),
        }
    }
}
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Scalar {
    Integer(Integer),
    Bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Both,
    Send,
    Receive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Message {
    Scalar(Scalar),
    Signal,
    Instant,
    Buffer(Element),
    String,
    Record(usize, Integer),
    OwnedRecord(usize, RecordLayout),
}

impl Message {
    pub(crate) fn from_ty(ty: Ty) -> Option<Self> {
        Some(match ty {
            Ty::Number(kind) => Self::Scalar(Scalar::Integer(kind)),
            Ty::Bool => Self::Scalar(Scalar::Bool),
            Ty::Signal => Self::Signal,
            Ty::Instant => Self::Instant,
            Ty::Buffer(e) => Self::Buffer(e),
            Ty::String => Self::String,
            Ty::Record(id, width) => Self::Record(id, width),
            // Owned buffers and strings move together with the record.
            // No view, file or nested channel may enter a queue.
            Ty::OwnedRecord(id, layout) if layout.files == 0 && layout.nested == 0 => {
                Self::OwnedRecord(id, layout)
            }
            _ => return None,
        })
    }

    pub(crate) fn ty(self) -> Ty {
        match self {
            Self::Scalar(s) => s.ty(),
            Self::Signal => Ty::Signal,
            Self::Instant => Ty::Instant,
            Self::Buffer(e) => Ty::Buffer(e),
            Self::String => Ty::String,
            Self::Record(id, w) => Ty::Record(id, w),
            Self::OwnedRecord(id, layout) => Ty::OwnedRecord(id, layout),
        }
    }

    // Reserve a full aligned word for each integer field, including uint32.
    // Payload bytes stay in their original allocation across every handoff.
    pub(crate) fn words(self, fields: &[mir::RecordInfo]) -> i64 {
        let words = match self {
            Self::Scalar(_) | Self::Signal => 1,
            Self::Instant => 6,
            Self::Buffer(_) | Self::String => 3,
            Self::Record(id, _) => match &fields[id].native {
                Some(c) if c.depth > 0 => (c.size + 7) / 8,
                _ if !fields[id].nested.is_empty() => fields[id].words,
                _ => fields[id].integers.len(),
            },
            Self::OwnedRecord(_, layout) => {
                layout.integers + 3 * layout.descriptors + usize::from(layout.custom_drop)
            }
        };
        words.max(1) as i64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Channel {
    pub(crate) message: Message,
    pub(crate) direction: Direction,
}

impl Channel {
    // Two more words describe the slot stride and the optional destructor.
    pub(crate) const MAX_WORDS: i64 = i64::MAX / 8 - 8;
}

impl Scalar {
    fn name(self) -> &'static str {
        match self {
            Self::Integer(width) => width.name(),
            Self::Bool => "bool",
        }
    }

    fn ty(self) -> Ty {
        match self {
            Self::Integer(width) => width.ty(),
            Self::Bool => Ty::Bool,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Callback {
    Scalar {
        parameters: [Option<Scalar>; Callback::MAX_INPUTS],
        output: Option<Scalar>,
    },
    // Retain the graph-wide identity and layout of the borrowed fs.DirEntry.
    WalkDir(usize, RecordLayout),
    TextMapper,
    ByteMapper,
}

impl Callback {
    const MAX_INPUTS: usize = 8;
}

impl fmt::Display for Callback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (parameters, output) = match self {
            Self::Scalar { parameters, output } => (parameters, output),
            Self::WalkDir(..) => return f.write_str("func(&string, &fs.DirEntry, error) error"),
            Self::TextMapper => return f.write_str("func(&string) string"),
            Self::ByteMapper => return f.write_str("func(&[]byte) []byte"),
        };
        f.write_str("func(")?;
        for (i, input) in parameters.iter().flatten().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(input.name())?;
        }
        f.write_str(")")?;
        if let Some(out) = output {
            write!(f, " {}", out.name())?;
        }
        Ok(())
    }
}

// Each suffix names a private pair of checked Gown functions in encoding/gob.
const GOB_VALUES: &[(Ty, &str)] = &[
    (Ty::Bool, "Bool"),
    (Ty::INT, "Int"),
    (Ty::Number(Integer::Uint64), "Uint64"),
    (Ty::Float(Float::F32), "Float32"),
    (Ty::Float(Float::F64), "Float64"),
    (Ty::Buffer(Element::Byte), "Bytes"),
    (Ty::String, "String"),
    (Ty::Number(Integer::Int8), "Int8"),
    (Ty::Number(Integer::Int16), "Int16"),
    (Ty::Number(Integer::Int32), "Int32"),
    (Ty::Number(Integer::Uint8), "Uint8"),
    (Ty::Number(Integer::Uint16), "Uint16"),
    (Ty::Number(Integer::Uint32), "Uint32"),
];

impl Ty {
    pub(crate) const READER: Self = Self::Interface(0);
    pub(crate) const IO_WRITER: Self = Self::Interface(1);
    pub(crate) const READER_AT: Self = Self::Interface(2);
    pub(crate) const WRITER_AT: Self = Self::Interface(3);
    const COUNTS: Self = Self::Map(maps::Map::COUNTS);
    const INT: Self = Self::Number(Integer::Int);
    const UINT32: Self = Self::Number(Integer::Uint32);

    pub(crate) fn is_integer(self) -> bool {
        matches!(self, Self::Number(_))
    }
    pub(crate) fn integer(self) -> Integer {
        let Self::Number(k) = self else { unreachable!("checked integer") };
        k
    }

    pub(crate) fn record_id(self) -> Option<usize> {
        match self {
            Self::Record(id, _) | Self::OwnedRecord(id, ..) => Some(id),
            _ => None,
        }
    }

    // A cleanup obligation can exist even in an allocation-free core program.
    pub(crate) fn needs_alloc(self) -> bool {
        match self {
            Self::OwnedRecord(_, layout) => {
                layout.descriptors != 0 || layout.files != 0 || layout.nested != 0
            }
            _ => self.needs_release(),
        }
    }

    // The error status only carries immutable message and prefix pointers
    // and an offset. It has no frame borrow or cleanup obligation.
    pub(crate) fn worker_value(&self) -> bool {
        matches!(
            self,
            Self::Error | Self::Conn | Self::Listener | Self::Timer | Self::Ticker
        ) || self.shared_handle()
            || crate::Message::from_ty(*self).is_some()
    }

    pub(crate) fn shared_handle(self) -> bool {
        matches!(
            self,
            Self::Channel(_)
                | Self::Context
                | Self::Cancel
                | Self::CancelCause
                | Self::ContextStop
                | Self::Server
        )
    }

    pub(crate) fn is_cursor(self) -> bool {
        matches!(
            self,
            Self::BytesReader | Self::StringReader | Self::SectionReader
        )
    }

    pub(crate) fn needs_release(self) -> bool {
        matches!(
            self,
            Self::Buffer(_)
                | Self::Owners(..)
                | Self::ByteBuffer
                | Self::File
                | Self::Conn
                | Self::Listener
                | Self::Scanner
                | Self::Logger
                | Self::BufferedReader
                | Self::BufferedWriter
                | Self::CsvReader
                | Self::CsvWriter
                | Self::TabWriter
                | Self::LzwWriter
                | Self::Bzip2Reader
                | Self::TarReader
                | Self::TarWriter
                | Self::ZipWriter
                | Self::LzwReader
                | Self::FlateReader(_)
                | Self::FlateWriter(_)
                | Self::Mux
                | Self::Server
                | Self::Row
                | Self::Map(_)
                | Self::Channel(_)
                | Self::Context
                | Self::Cancel
                | Self::CancelCause
                | Self::ContextStop
                | Self::Timer
                | Self::Ticker
                | Self::WaitGroup
                | Self::GroupTicket
                | Self::Mutex
                | Self::RwMutex
                | Self::Once
                | Self::Cond
                | Self::CondLocker
                | Self::SyncMap
                | Self::SyncPool
                | Self::Atomic(_)
                | Self::OnceFn(_)
                | Self::ReadLocker
                | Self::String
                | Self::OwnedRecord(..)
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum ViewKind {
    Buffer(Element),
    Text,
}

impl ViewKind {
    pub(crate) fn ty(self) -> Ty {
        match self {
            Self::Buffer(element) => Ty::Buffer(element),
            Self::Text => Ty::String,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Element {
    Int,
    Byte,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Value,
    Shared,
    Unique,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    BitClear,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Op {
    fn bool_bit_error(self, at: Span) -> Option<Diagnostic> {
        let (op, logic) = match self {
            Self::BitOr => ("|", "||"),
            Self::BitAnd => ("&", "&&"),
            _ => return None,
        };
        Some(
            at.error("E102", format!("bitwise '{op}' requires integer operands"))
                .help(format!("use '{logic}' for Boolean operands")),
        )
    }

    fn negative_shift(at: Span) -> Diagnostic {
        at.error("E108", "shift count cannot be negative")
            .help("check the shift count before shifting")
    }

    // Counts are nonnegative and saturated at 64 for an unsigned 64-bit
    // input that cannot be represented by int. Counts never wrap.
    fn shifted(self, x: i64, n: i64, ty: Ty) -> i64 {
        let kind = ty.integer();
        let bits = i64::from(kind.bits());
        match self {
            Op::Shl if n >= bits => 0,
            Op::Shl => kind.wrap(x << n),
            Op::Shr if kind.signed() => x >> n.min(bits - 1),
            Op::Shr if n >= bits => 0,
            Op::Shr => ((x as u64) >> n) as i64,
            _ => unreachable!(),
        }
    }

    fn zero_divisor(self, at: Span) -> Diagnostic {
        let message = match self {
            Self::Div => "integer division by zero",
            Self::Rem => "integer remainder by zero",
            _ => unreachable!(),
        };
        at.error("E107", message)
            .help("check that the divisor is nonzero before this operation")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Host,
    CortexM4,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    Core,
    Alloc,
    #[default]
    Std,
}
/// C source used to link pooled host programs. Sequential binaries never need it.
pub const TASK_RUNTIME: &str = include_str!("llvm/scheduler/runtime.c");
/// Host TCP implementation, linked only for checked network operations.
pub const NET_RUNTIME: &str = include_str!("llvm/net.c");

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub library: bool,
    pub target: Target,
    pub profile: Profile,
    pub external_allocator: bool,
    /// Link TASK_RUNTIME for host task launches. Standalone IR defaults to native threads.
    pub pool_tasks: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Linkage {
    Internal,
    Import,
    Export,
}

/// A local dependency. The compiler never interprets the import path as a filename.
#[derive(Clone, Copy)]
pub struct Package<'a> {
    pub path: &'a str,
    pub source: &'a str,
}

/// Reports whether a local mapping may use this import name. A bundled
/// package, an absolute path and a parent reference are never valid here.
pub fn is_local_package_path(path: &str) -> bool {
    sema::valid_path(path)
}

/// Optional source provider for imports without an explicit mapping.
/// Each reachable, valid local path is requested at most once per compilation.
/// Keep successful loads in request order to resolve diagnostic indices.
pub trait PackageLoader {
    /// Expand a checked pattern into slash-separated names under the
    /// declaring package. Providers without a directory index still support
    /// literal files. The compiler validates and deduplicates the result.
    fn match_assets(
        &mut self,
        _package: Option<&str>,
        pattern: &embed::Pattern,
    ) -> std::result::Result<Vec<String>, String> {
        match pattern.literal() {
            Some(path) => Ok(vec![path.to_owned()]),
            None => Err("embedded file provider does not support wildcards".into()),
        }
    }

    /// Read a validated slash-separated file relative to the declaring
    /// package. None denotes the entry package. In-memory builds have no
    /// implicit access to files on the compiler's host.
    fn load_asset(
        &mut self,
        _package: Option<&str>,
        _path: &str,
    ) -> std::result::Result<Vec<u8>, String> {
        Err("no embedded file provider".into())
    }

    fn load(&mut self, path: &str) -> std::result::Result<&str, String>;
    /// Return all files of a package in deterministic declaration order.
    fn load_files(&mut self, path: &str) -> std::result::Result<Vec<&str>, String> {
        self.load(path).map(|s| vec![s])
    }
}

/// Explicit packages come first, followed by successful loader calls in order.
/// None denotes the entry file unless diagnostic.standard identifies a bundled source.
#[derive(Debug, PartialEq, Eq)]
pub struct PackageDiagnostic {
    pub package: Option<usize>,
    pub diagnostic: Diagnostic,
}

impl From<Diagnostic> for PackageDiagnostic {
    fn from(diagnostic: Diagnostic) -> Self {
        Self {
            package: None,
            diagnostic,
        }
    }
}

type PackageResult<T> = std::result::Result<T, PackageDiagnostic>;

fn validate_options(options: Options) -> Result<()> {
    if options.target == Target::CortexM4 && options.profile != Profile::Core {
        return Err(
            Span { line: 1, column: 1 }.error("E302", "Cortex-M4 requires the core profile")
        );
    }
    if options.external_allocator && options.profile == Profile::Core {
        return Err(Span { line: 1, column: 1 }.error("E302", "core cannot select an allocator"));
    }
    Ok(())
}

/// Number of diagnostic lines occupied by a source including the EOF marker.
pub fn source_lines(source: &str) -> usize {
    source.lines().count() + 1
}

fn checked(
    source: &[&str],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<mir::Program> {
    validate_options(options)?;
    sema::lower(
        frontend::parse_files(source, options.library)?,
        options,
        packages,
        loader,
        None,
    )
}

pub fn check_with_packages(
    source: &str,
    options: Options,
    packages: &[Package<'_>],
) -> PackageResult<()> {
    check_with_loader(source, options, packages, None)
}

pub fn emit_llvm_with_packages(
    source: &str,
    options: Options,
    packages: &[Package<'_>],
) -> PackageResult<String> {
    emit_llvm_with_loader(source, options, packages, None)
}

/// Validate the entry file and its reachable dependencies with optional discovery.
pub fn check_with_loader(
    source: &str,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<()> {
    check_files(&[source], options, packages, loader)
}

/// Validate a package in declaration order. Lines include each preceding
/// file's EOF marker as specified by `source_lines`.
pub fn check_files(
    sources: &[&str],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<()> {
    checked(sources, options, packages, loader).map(|_| ())
}

/// Resolve imports and complete the same validation as `check_with_loader` before emission.
pub fn emit_llvm_with_loader(
    source: &str,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    emit_llvm_files(&[source], options, packages, loader)
}

/// Describe a checked package, including each borrow's caller-visible origin.
pub fn doc_files(
    sources: &[&str],
    mut options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    let module = frontend::parse_files(sources, true)?;
    options.library = module.package != "main";
    checked(sources, options, packages, loader)?;
    Ok(frontend::public_api(module, sources)?)
}

/// Attach line tables for the entry package. Keep normal IR path-independent.
pub fn emit_debug_files(
    sources: &[(&str, &str)],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    let texts = sources.iter().map(|&(_, s)| s).collect::<Vec<_>>();
    let program = checked(&texts, options, packages, loader)?;
    Ok(llvm::with_sources(&program, options, sources))
}

/// Generate the public C declarations after exactly the same checks as LLVM.
pub fn emit_header_files(
    sources: &[&str],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    let program = checked(sources, options, packages, loader)?;
    Ok(header::generate(
        &program.functions,
        options.external_allocator,
    ))
}

/// Validate and emit one module for the package and its reachable imports.
pub fn emit_llvm_files(
    sources: &[&str],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    Ok(llvm::module(
        &checked(sources, options, packages, loader)?,
        options,
    ))
}

pub fn check_with(source: &str, options: Options) -> Result<()> {
    check_with_packages(source, options, &[]).map_err(|e| e.diagnostic)
}

pub fn emit_llvm_with(source: &str, options: Options) -> Result<String> {
    emit_llvm_with_packages(source, options, &[]).map_err(|e| e.diagnostic)
}
pub fn check(source: &str) -> Result<()> {
    check_with(source, Options::default())
}
pub fn emit_llvm(source: &str) -> Result<String> {
    emit_llvm_with(source, Options::default())
}
