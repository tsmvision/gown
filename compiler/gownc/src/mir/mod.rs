//! Typed instructions. A Place identifies a whole local or one field or element.
use crate::{Element, Integer, Linkage, Mode, Op, Span, Ty};

// Some imports affect the output even with no public declarations.
// Record them after resolving the complete reachable package graph.
pub(crate) struct Program {
    pub(crate) functions: Vec<Function>,
    pub(crate) embed_tzdata: bool,
    pub(crate) test_helpers: Option<TestHelpers>,
}

pub(crate) struct TestHelpers {
    pub(crate) state: Ty,
    pub(crate) interface: Ty,
    pub(crate) entry: String,
}

pub(crate) type Slot = usize;
pub(crate) type Temp = usize;

// The first entry supplies the text of a zero StructuralError.
// The other entries are private to the pinned bzip2 reader. Each
// structural cause has one identity, independent of its rendered text.
pub(crate) const BZIP2_ERRORS: &[(&str, &str)] = &[
    ("", "bzip2 data invalid: "),
    ("badMagic", "bzip2 data invalid: bad magic value"),
    (
        "badEncoding",
        "bzip2 data invalid: non-Huffman entropy encoding",
    ),
    ("badLevel", "bzip2 data invalid: invalid compression level"),
    ("noSymbols", "bzip2 data invalid: no symbols in input"),
    ("largeTreeIndex", "bzip2 data invalid: tree index too large"),
    ("emptyTree", "bzip2 data invalid: empty Huffman tree"),
    (
        "equalSymbols",
        "bzip2 data invalid: equal symbols in Huffman tree",
    ),
    (
        "badWidth",
        "bzip2 data invalid: Huffman length out of range",
    ),
    (
        "randomizedData",
        "bzip2 data invalid: deprecated randomized files",
    ),
    (
        "badTreeCount",
        "bzip2 data invalid: invalid number of Huffman trees",
    ),
    ("noSelectors", "bzip2 data invalid: no tree selectors given"),
    (
        "missingSelector",
        "bzip2 data invalid: insufficient selector indices for number of symbols",
    ),
    ("largeRepeat", "bzip2 data invalid: repeat count too large"),
    (
        "repeatOverflow",
        "bzip2 data invalid: repeats past end of block",
    ),
    (
        "blockOverflow",
        "bzip2 data invalid: data exceeds block size",
    ),
    ("badStart", "bzip2 data invalid: origPtr out of bounds"),
    ("badBlockCRC", "bzip2 data invalid: block checksum mismatch"),
    ("badMarker", "bzip2 data invalid: bad magic value found"),
    ("badFileCRC", "bzip2 data invalid: file checksum mismatch"),
    (
        "badContinuation",
        "bzip2 data invalid: bad magic value in continuation file",
    ),
];

// Each sentinel has one identity, even across nested imports. Messages from
// go1.0.1 src/pkg/io/{io,pipe}.go and src/pkg/bytes/buffer.go, and
// go1.27.5 src/internal/strconv/atoi.go, src/io/io.go, src/bufio/{scan,bufio}.go
// and src/internal/oserror/errors.go (see llvm/scheduler/LICENSE and PATENTS).
pub(crate) const PACKAGE_ERRORS: &[(&str, &str, &str)] = &[
    ("io", "ErrShortWrite", "short write"),
    ("io", "ErrShortBuffer", "short buffer"),
    ("io", "ErrUnexpectedEOF", "unexpected EOF"),
    ("io", "ErrClosedPipe", "io: read/write on closed pipe"),
    (
        "io",
        "ErrNoProgress",
        "multiple Read calls return no data or error",
    ),
    (
        "bufio",
        "ErrInvalidUnreadByte",
        "bufio: invalid use of UnreadByte",
    ),
    (
        "bufio",
        "ErrInvalidUnreadRune",
        "bufio: invalid use of UnreadRune",
    ),
    ("bufio", "ErrBufferFull", "bufio: buffer full"),
    ("bufio", "ErrNegativeCount", "bufio: negative count"),
    ("bufio", "ErrTooLong", "bufio.Scanner: token too long"),
    (
        "bufio",
        "ErrNegativeAdvance",
        "bufio.Scanner: SplitFunc returns negative advance count",
    ),
    (
        "bufio",
        "ErrAdvanceTooFar",
        "bufio.Scanner: SplitFunc returns advance count beyond input",
    ),
    (
        "bufio",
        "ErrBadReadCount",
        "bufio.Scanner: Read returned impossible count",
    ),
    ("bufio", "ErrFinalToken", "final token"),
    // go1.27.5 src/io/fs/walk.go.
    ("fs", "SkipDir", "skip this directory"),
    ("fs", "SkipAll", "skip everything and stop the walk"),
    ("bytes", "ErrTooLarge", "bytes.Buffer: too large"),
    ("strconv", "ErrRange", "value out of range"),
    ("strconv", "ErrSyntax", "invalid syntax"),
    ("strconv", "ErrBase", "invalid base"),
    ("strconv", "ErrBitSize", "invalid bit size"),
    // go1.27.5 src/encoding/csv/reader.go.
    ("csv", "ErrBareQuote", "bare \" in non-quoted-field"),
    (
        "csv",
        "ErrQuote",
        "extraneous or missing \" in quoted-field",
    ),
    ("csv", "ErrFieldCount", "wrong number of fields"),
    ("csv", "ErrTrailingComma", "extra delimiter at end of line"),
    // go1.27.5 src/archive/zip/reader.go.
    ("zip", "ErrFormat", "zip: not a valid zip file"),
    (
        "zip",
        "ErrAlgorithm",
        "zip: unsupported compression algorithm",
    ),
    ("zip", "ErrChecksum", "zip: checksum error"),
    // go1.27.5 src/archive/tar/common.go.
    ("tar", "ErrHeader", "archive/tar: invalid tar header"),
    ("tar", "ErrWriteTooLong", "archive/tar: write too long"),
    (
        "tar",
        "ErrFieldTooLong",
        "archive/tar: header field too long",
    ),
    (
        "tar",
        "ErrWriteAfterClose",
        "archive/tar: write after close",
    ),
    // go1.27.5 src/compress/gzip/gunzip.go.
    ("gzip", "ErrChecksum", "gzip: invalid checksum"),
    ("gzip", "ErrHeader", "gzip: invalid header"),
    // go1.27.5 src/compress/zlib/reader.go.
    ("zlib", "ErrChecksum", "zlib: invalid checksum"),
    ("zlib", "ErrDictionary", "zlib: invalid dictionary"),
    ("zlib", "ErrHeader", "zlib: invalid header"),
];
pub(crate) type Label = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathKind {
    Slash,
    Host,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FileError {
    Invalid,
    Permission,
    Exist,
    NotExist,
    Closed,
}

impl FileError {
    pub(crate) fn named(field: &str) -> Option<Self> {
        Some(match field {
            "ErrInvalid" => Self::Invalid,
            "ErrPermission" => Self::Permission,
            "ErrExist" => Self::Exist,
            "ErrNotExist" => Self::NotExist,
            "ErrClosed" => Self::Closed,
            _ => return None,
        })
    }
}

pub(crate) fn package_error(package: &str, member: &str) -> bool {
    PACKAGE_ERRORS
        .iter()
        .any(|&(pkg, ident, _)| package == pkg && member == ident)
}

#[derive(Clone, Copy)]
pub(crate) enum ByteSearch {
    First,
    Last,
}

impl ByteSearch {
    pub(crate) fn resolve(symbol: &str) -> Option<Self> {
        match symbol {
            "bytes.IndexByte" | "strings.IndexByte" => Some(Self::First),
            "bytes.LastIndexByte" | "strings.LastIndexByte" => Some(Self::Last),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub(crate) slot: Slot,
    pub(crate) index: Option<Operand>,
}
impl Place {
    pub(crate) fn local(slot: Slot) -> Self {
        Self { slot, index: None }
    }
    pub(crate) fn element(slot: Slot, index: Operand) -> Self {
        Self {
            slot,
            index: Some(index),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Local {
    pub(crate) at: Span,
    pub(crate) name: String,
    pub(crate) ty: Ty,
    pub(crate) mode: Mode,
}
// The backend groups fields with the same storage class but the type
// checker keeps the exact type of each descriptor. Never treat a byte
// buffer as validated text just because both have the same layout.
#[derive(Clone)]
pub(crate) struct CLayout {
    pub(crate) members: Vec<Ty>,
    pub(crate) offsets: Vec<usize>,
    pub(crate) size: usize,
    pub(crate) widest: Integer,
    pub(crate) depth: usize,
}

#[derive(Clone)]
pub(crate) struct RecordInfo {
    // Set only for the nominal type in the bundled strings package.
    pub(crate) string_builder: bool,
    pub(crate) native: Option<CLayout>,
    // Retain names only for records with a declared native layout.
    pub(crate) c_names: Option<std::rc::Rc<(String, Vec<String>)>>,
    // Storage index and export status of each embedded child.
    pub(crate) embedded: Vec<(usize, bool)>,
    pub(crate) owned: bool,
    pub(crate) nested: Vec<Ty>,
    pub(crate) depth: usize,
    pub(crate) words: usize,
    pub(crate) integers: Vec<Integer>,
    pub(crate) descriptors: Vec<Ty>,
}
impl RecordInfo {
    pub(crate) fn member(&self, parent: Ty, index: usize) -> Ty {
        match parent {
            Ty::Record(..) => match &self.native {
                Some(c) => c.members[index],
                None if index < self.integers.len() => self.integers[index].ty(),
                None => self.nested[index - self.integers.len()],
            },
            Ty::OwnedRecord(_, layout) => match layout.field(index) {
                (0, member) => self.integers[member].ty(),
                (1, member) => self.descriptors[member],
                (2, _) => Ty::File,
                (3, member) => self.nested[member],
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }
}
pub(crate) type RecordFields = std::rc::Rc<Vec<RecordInfo>>;

#[derive(Clone)]
pub(crate) struct Function {
    pub(crate) source: Option<Span>,
    // The bundled source of this body, independent of debug emission.
    pub(crate) standard: Option<&'static crate::StandardSource>,
    pub(crate) record_fields: RecordFields,
    pub(crate) is_cleanup: bool,
    pub(crate) linkage: Linkage,
    pub(crate) name: String,
    pub(crate) ret: Vec<Ty>,
    pub(crate) params: usize,
    pub(crate) locals: Vec<Local>,
    pub(crate) code: Vec<Instruction>,
}
impl Function {
    pub(crate) fn ty(&self, place: Place) -> Ty {
        match (self.locals[place.slot].ty, place.index) {
            (ty, None) => ty,
            (ty @ (Ty::Record(id, _) | Ty::OwnedRecord(id, _)), Some(Operand::Literal(i))) => {
                self.record_fields[id].member(ty, i as usize)
            }
            (Ty::CsvReader, Some(Operand::Literal(3 | 4)))
            | (Ty::CsvWriter, Some(Operand::Literal(1))) => Ty::Bool,
            (Ty::Array(_, kind), _) => kind.ty(),
            (Ty::Owners(k, _), _) => k.ty(),
            _ => Ty::INT,
        }
    }
}
#[derive(Clone)]
pub(crate) struct Instruction {
    pub(crate) at: Span,
    pub(crate) op: Action,
}
#[derive(Clone)]
pub(crate) struct Choice {
    pub(crate) at: Span,
    pub(crate) handle: Operand,
    pub(crate) ty: Ty,
    pub(crate) send: Option<Operand>,
}

#[derive(Clone)]
pub(crate) enum MapKey {
    Literal(String),
    Read(Place),
    Transfer(Operand),
    Scalar(Operand),
}

// Every table entry is a checked function pointer. Projection copies a
// pointer from another borrowed interface without extending its lifetime.
#[derive(Clone)]
pub(crate) enum MethodRef {
    Direct(String),
    Project(usize),
}

#[derive(Clone)]
pub(crate) enum Action {
    Embedded(Slot, std::rc::Rc<crate::frontend::embed::Files>),
    Load(Temp, Place),
    // Generated only for the body of a loop guarded by index < len.
    RangeLoad(Temp, Place),
    Store(Place, Operand),
    Zero(Slot),
    Move(Temp, Slot),
    Length(Temp, Slot, bool),
    Slice(Temp, Slot, (Operand, Span), (Operand, Span)),
    // Owners yield a read-only slot pointer. The binding records the map
    // as its origin. Scalar lookups and takes yield independent values.
    MapLookup(Temp, Option<Temp>, Slot, MapKey),
    MapTake(Temp, Temp, Slot, MapKey),
    MapBind(Slot, Place, Temp),
    MapIter(Temp, Slot, Operand, bool),
    // Each communication consumes one retained handle, never the caller's binding.
    MakeChannel(Temp, Operand, crate::Message),
    Send(Operand, Operand, Ty),
    Receive(Temp, Temp, Operand, Ty),
    CheckClose(Operand),
    CloseChannel(Operand),
    // Select commits exactly one operation (or returns -1 for default).
    // A receive destination is evaluated only on the winning path.
    Select(Temp, Vec<Choice>, bool),
    Selected(Temp, Temp, usize, Ty),
    MapSet(Slot, MapKey, Option<Operand>), // None deletes a key.
    Make(Temp, Element, Operand, Operand),
    // A fixed array starts with vacant slots. An owner slice starts empty.
    Vacant(Slot, crate::OwnedItem, usize),
    NewOwners(Temp, crate::OwnedItem, Operand, Operand),
    PushOwner(Temp, crate::OwnedItem, Operand, Operand),
    TakeOwner(Temp, Place),
    CloneOwners(Temp, Slot),
    ByteLiteral(Temp, Vec<u8>),
    Append(Temp, Element, Operand, Operand),
    ReserveClose(Slot),
    Interface(Slot, Place, Vec<MethodRef>),
    // Cursors borrow immutable input. Other adapters borrow streams
    // exclusively. Keep all endpoints alive, including nested inputs.
    StreamBorrow(Slot, Vec<Place>, Temp),
    EndOfFile(Temp),
    ContextError(Temp, bool),
    NoRows(Temp),
    BadPattern(Temp, PathKind),
    Release(Place),
    Discard(Temp, Ty),
    // The user-defined cleanup method has already returned its status.
    ReleaseFields(Temp, Ty),
    // The originating place drives lifetime checks. The optional result
    // supplies a borrowed buffer descriptor or an HTTP header pointer.
    Bind(Slot, Place, Option<Temp>),
    Bounds(Operand, usize),
    CheckByte(Operand),
    Compute(Temp, Op, Operand, Operand, Ty),
    Convert(Temp, Operand, Integer, Integer),
    ShiftCount(Temp, Operand),
    FloatCast(Temp, Operand, Ty, Ty),
    FloatNeg(Temp, Operand, crate::Float),
    Call(Vec<(Temp, Ty)>, String, Vec<Argument>),
    // A callback parameter is immutable and lives only for this call.
    Invoke(Option<(Temp, Ty)>, Slot, Vec<Argument>),
    // The detached boundary applies only to the outer call. Argument
    // expressions finish synchronously before a task could be scheduled.
    Detached(String, Vec<Argument>),
    // Only independent, checked values can enter a worker's argument packet.
    Launch(String, Vec<(Operand, Ty)>),
    // The trigger and captures are evaluated once. Only timers can replay.
    AfterFunc(Temp, AfterTrigger, String, Vec<(Operand, Ty)>),
    // Nested registrations need a runtime stack. The level is the number
    // of earlier unconditional calls, so the two kinds interleave in LIFO order.
    PushDefer(usize, String, Vec<(Operand, Ty)>),
    DrainDefers(usize),
    Print(Operand, Ty),
    PrintError(Operand),
    PrintString(Place),
    OwnedText(Temp, String),
    StaticText(Slot, String),
    FileError(Temp, FileError),
    Text(String),
    Label(Label),
    Jump(Label),
    Branch(Operand, Label, Label),
    Return(Vec<Operand>),
    ReturnView(Slot),
}
#[derive(Clone)]
pub(crate) enum Argument {
    Value(Operand, Ty, Span),
    Borrow(Place, bool, Span),
    Text(String),
    StaticString(String),
    Function(String),
    Forward(Slot, Span),
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum AfterTrigger {
    Timer(Operand),
    Cancellation(Operand),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Operand {
    Nil,
    Literal(i64),
    Temp(Temp),
}

impl Function {
    pub(crate) fn successors(&self) -> Vec<Vec<usize>> {
        let mut labels = std::collections::HashMap::new();
        for (i, inst) in self.code.iter().enumerate() {
            if let Action::Label(id) = inst.op {
                labels.insert(id, i);
            }
        }
        self.code
            .iter()
            .enumerate()
            .map(|(i, inst)| match inst.op {
                Action::Jump(id) => vec![labels[&id]],
                Action::Branch(_, a, b) => vec![labels[&a], labels[&b]],
                Action::Return(_) | Action::ReturnView(_) => vec![],
                _ => vec![i + 1],
            })
            .collect()
    }
}
