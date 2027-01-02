//! LLVM IR using opaque pointers and the C ABI for console output.
mod afterfunc;
mod atomic;
mod bool_abi;
mod channels;
mod debug;
mod defer;
mod float;
mod interfaces;
mod issues;
mod maps;
mod oncefunc;
mod owners;
mod tasks;
mod test_helpers;
mod unicode;
mod zoneinfo;
use crate::mir::*;
use crate::{Element, Framing, Integer, Linkage, Mode, Op, Options, RecordLayout, Target, Ty};
use bool_abi::BoolAbi;
use std::fmt::Write;

fn pattern_error(kind: PathKind) -> &'static str {
    match kind {
        PathKind::Slash => "@.bad_pattern",
        PathKind::Host => "@.filepath_bad_pattern",
    }
}

fn value(v: &Operand) -> String {
    match v {
        Operand::Nil => "zeroinitializer".into(),
        Operand::Temp(t) => format!("%t{t}"),
        Operand::Literal(n) => n.to_string(),
    }
}
fn width(kind: Element) -> usize {
    match kind {
        Element::Int => 8,
        Element::Byte => 1,
    }
}
// The last component of a custom owner records whether cleanup is due.
// A moved slot is all zeroes, distinct from an initialized zero value.
fn record_type(id: usize, layout: RecordLayout) -> (String, Option<usize>) {
    let mut groups = vec![format!("%record.{id}")];
    if layout.descriptors != 0 || layout.files != 0 || layout.nested != 0 {
        groups.push(format!("[{} x %buf]", layout.descriptors));
    }
    if layout.files != 0 || layout.nested != 0 {
        groups.push(format!("[{} x ptr]", layout.files));
    }
    if layout.nested != 0 {
        groups.push(format!("%nested.{id}"));
    }
    let active = layout.custom_drop.then_some(groups.len());
    if layout.custom_drop {
        groups.push("i1".into());
    }
    (format!("{{ {} }}", groups.join(", ")), active)
}

fn ty(t: Ty) -> String {
    match t {
        Ty::Bool | Ty::Signal | Ty::DiscardWriter | Ty::ReflectType | Ty::CorruptInput(_) => {
            "i64".into()
        }
        Ty::Location => "i128".into(),
        Ty::Instant => "%instant".into(),
        Ty::Number(k) => format!("i{}", k.bits()),
        Ty::Float(k) => format!("i{}", k.bits()),
        Ty::Owners(..) | Ty::Mux | Ty::Buffer(_) | Ty::View(_) | Ty::Map(_) | Ty::String => {
            "%buf".into()
        }
        Ty::Channel(_)
        | Ty::Context
        | Ty::Server
        | Ty::Cancel
        | Ty::CancelCause
        | Ty::ContextStop
        | Ty::Timer
        | Ty::Ticker
        | Ty::WaitGroup
        | Ty::GroupTicket
        | Ty::Mutex
        | Ty::RwMutex
        | Ty::Once
        | Ty::Cond
        | Ty::CondLocker
        | Ty::SyncMap
        | Ty::SyncPool
        | Ty::Atomic(_)
        | Ty::OnceFn(_)
        | Ty::ReadLocker
        | Ty::Request
        | Ty::Writer
        | Ty::Header
        | Ty::Driver
        | Ty::ExecDriver
        | Ty::Callback(..)
        | Ty::Handler
        | Ty::RoutePattern
        | Ty::HeaderName
        | Ty::File
        | Ty::Interface(_)
        | Ty::DecodeError
        | Ty::TextLiteral => "ptr".into(),
        Ty::Database => "{ ptr, ptr }".into(),
        Ty::SqlResult => "{ i64, i64, %error }".into(),
        Ty::Row => "{ %buf, %error }".into(),
        Ty::ByteBuffer => "%bytes.buffer".into(),
        Ty::Scanner => "%scanner".into(),
        Ty::BufferedReader => "%bufio.reader".into(),
        Ty::BufferedWriter => "%bufio.writer".into(),
        Ty::CsvReader => "%csv.reader".into(),
        Ty::CsvWriter => "%csv.writer".into(),
        Ty::TabWriter => "%tabwriter.writer".into(),
        Ty::ZipWriter => "%zip.writer".into(),
        Ty::ZipEntry => "%zip.entry".into(),
        Ty::TarReader
        | Ty::TarWriter
        | Ty::Bzip2Reader
        | Ty::LzwWriter
        | Ty::LzwReader
        | Ty::FlateReader(_)
        | Ty::FlateWriter(_) => "%compressed.stream".into(),
        Ty::GobEncoder | Ty::GobDecoder => "ptr".into(),
        Ty::Logger => "%logger".into(),
        Ty::HexDumper => "%hex.dumper".into(),
        Ty::CodecWriter(crate::Codec::Hex) | Ty::CodecReader(crate::Codec::Hex) => {
            "%codec.stream".into()
        }
        Ty::CodecWriter(codec) | Ty::CodecReader(codec) => format!("%{}.stream", codec.package()),
        Ty::NopReader(_) => "%io.nop".into(),
        Ty::StreamReader => "%io.reader".into(),
        Ty::MultiReader | Ty::MultiWriter => "%io.multi".into(),
        Ty::OffsetWriter => "%io.offset".into(),
        Ty::SectionReader => "%io.section".into(),
        Ty::BytesReader | Ty::StringReader => "%cursor".into(),
        Ty::Conn | Ty::Listener => "%socket".into(),
        Ty::Error => "%error".into(),
        Ty::OwnedRecord(record, layout) => record_type(record, layout).0,
        Ty::Record(id, _) => format!("%record.{id}"),
        Ty::Array(n, k) => format!("[{n} x i{}]", k.bits()),
    }
}
fn result_type(types: &[Ty]) -> String {
    match types {
        [] => "void".into(),
        &[t] => ty(t),
        _ => format!(
            "{{ {} }}",
            types.iter().map(|&t| ty(t)).collect::<Vec<_>>().join(", ")
        ),
    }
}

fn return_values(id: usize, f: &Function, values: &[Operand], abi: &BoolAbi<'_>) -> String {
    let result = result_type(&f.ret);
    match values {
        [] if f.name == "main" => "ret i32 0".into(),
        [] => "ret void".into(),
        [x] if abi.returns_i1(&f.name) => format!(
            "%returned{id} = icmp ne i64 {}, 0\n  ret i1 %returned{id}",
            value(x)
        ),
        [x] => format!("ret {result} {}", value(x)),
        _ => {
            let mut code = String::new();
            let mut prev = String::from("undef");
            for (i, (x, &kind)) in values.iter().zip(&f.ret).enumerate() {
                let name = format!("%ret{id}.{i}");
                write!(
                    code,
                    "{name} = insertvalue {result} {prev}, {} {}, {i}\n  ",
                    ty(kind),
                    value(x)
                )
                .unwrap();
                prev = name;
            }
            format!("{code}ret {result} {prev}")
        }
    }
}

fn signature(f: &Function, abi: &BoolAbi<'_>) -> String {
    if f.name == "main" {
        return "i32 @main()".into();
    }
    let params = f.locals[..f.params]
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let t = if s.ty == Ty::Bool && s.mode == Mode::Value && abi.takes_i1(&f.name) {
                abi.param.into()
            } else if s.mode == Mode::Value {
                ty(s.ty)
            } else {
                "ptr".into()
            };
            format!("{t} %a{i}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    let result = if abi.returns_i1(&f.name) {
        abi.result.into()
    } else {
        result_type(&f.ret)
    };
    if f.linkage == Linkage::Internal {
        format!("internal {result} @gown.{}({params})", f.name)
    } else {
        format!("{result} @{}({params})", f.name)
    }
}

fn address(f: &Function, addr: &[String], p: Place, seq: &mut usize, out: &mut String) -> String {
    let root = &addr[p.slot];
    if let Some(pos) = p.index {
        let name = format!("%p{seq}");
        *seq += 1;
        if let (kind @ (Ty::CsvReader | Ty::CsvWriter), Operand::Literal(i)) =
            (f.locals[p.slot].ty, pos)
        {
            // The private buffered stream occupies the first slot.
            writeln!(
                out,
                "  {name} = getelementptr {}, ptr {root}, i32 0, i32 {}",
                ty(kind),
                i + 1
            )
            .unwrap();
            return name;
        }
        if let (Ty::Record(id, _), Operand::Literal(i)) = (f.locals[p.slot].ty, pos) {
            writeln!(
                out,
                "  {name} = getelementptr %record.{id}, ptr {root}, i32 0, i32 {i}"
            )
            .unwrap();
            return name;
        }
        if let (Ty::OwnedRecord(_, layout), Operand::Literal(i)) = (f.locals[p.slot].ty, pos) {
            let (group, offset) = layout.field(i as usize);
            writeln!(
                out,
                "  {name} = getelementptr {}, ptr {root}, i32 0, i32 {group}, i32 {offset}",
                ty(f.locals[p.slot].ty)
            )
            .unwrap();
            return name;
        }
        if let Ty::Owners(k, _) = f.locals[p.slot].ty {
            writeln!(
                out,
                "  {name} = call ptr @buf.at(ptr {root}, i64 {}, i64 {})",
                value(&pos),
                owners::stride(k)
            )
            .unwrap();
            return name;
        }
        let element = match f.locals[p.slot].ty {
            Ty::Buffer(e) => Some(e),
            Ty::String => Some(Element::Byte),
            _ => None,
        };
        if let Some(e) = element {
            writeln!(
                out,
                "  {name} = call ptr @buf.at(ptr {root}, i64 {}, i64 {})",
                value(&pos),
                width(e)
            )
            .unwrap();
            return name;
        }
        writeln!(
            out,
            "  {name} = getelementptr {}, ptr {root}, i64 0, i64 {}",
            ty(f.locals[p.slot].ty),
            value(&pos)
        )
        .unwrap();
        name
    } else {
        root.clone()
    }
}
fn initialize(kind: Ty, dest: &str, id: usize) -> String {
    let (record, active) = match kind {
        Ty::OwnedRecord(record, layout) => record_type(record, layout),
        _ => (ty(kind), None),
    };
    match active {
        Some(index) => format!("%active{id} = insertvalue {record} zeroinitializer, i1 true, {index}\n  store {record} %active{id}, ptr {dest}, align 8"),
        None => format!("store {record} zeroinitializer, ptr {dest}, align 8"),
    }
}

// Both discarded SSA results and values released from slots use this guard.
// The method borrows the old value until it returns, before field teardown.
fn cleanup_wrapper(f: &Function, attrs: &str) -> String {
    let Ty::OwnedRecord(id, layout) = f.locals[0].ty else { unreachable!() };
    let (record, Some(index)) = record_type(id, layout) else { unreachable!() };
    format!(
        "
define internal void @gown.cleanup.{id}({record} %owner){attrs} {{
entry:
  %active = extractvalue {record} %owner, {index}
  br i1 %active, label %run, label %done
run:
  %receiver = alloca {record}, align 8
  store {record} %owner, ptr %receiver, align 8
  call {} @gown.{}(ptr %receiver)
  br label %done
done:
  ret void
}}
",
        result_type(&f.ret),
        f.name
    )
}

fn drop_value(kind: Ty, value: &str, id: usize) -> String {
    if let Ty::Map(m) = kind {
        return format!("call void @map.drop.{}(%buf {value})", maps::symbol(m));
    }
    if let Ty::Owners(k, _) = kind {
        return format!("call void @owners.drop.{}(%buf {value})", owners::symbol(k));
    }
    if kind == Ty::Atomic(crate::atomic::Atomic::Pointer) {
        return format!("call void @atomic.pointer.release(ptr {value})");
    }
    if matches!(
        kind,
        Ty::Mutex | Ty::RwMutex | Ty::ReadLocker | Ty::Once | Ty::Atomic(_)
    ) {
        return format!("call void @sync.release(ptr {value})");
    }
    if matches!(kind, Ty::OnceFn(_)) {
        return format!("call void @once.release(ptr {value})");
    }
    if matches!(kind, Ty::Cond | Ty::CondLocker) {
        return format!("call void @cond.release(ptr {value})");
    }
    if kind == Ty::SyncPool {
        return format!("call void @sync.pool.release(ptr {value})");
    }
    if kind == Ty::SyncMap {
        return format!("call void @sync.map.release(ptr {value})");
    }
    if kind == Ty::GroupTicket {
        return format!("call void @group.finish(ptr {value})");
    }
    if kind == Ty::WaitGroup {
        return format!("call void @group.release(ptr {value})");
    }
    if kind.shared_handle() || matches!(kind, Ty::Timer | Ty::Ticker) {
        return format!("call void @chan.release(ptr {value})");
    }
    if kind == Ty::Row {
        return format!("%row{id} = extractvalue {{ %buf, %error }} {value}, 0\n  call void @buf.drop(%buf %row{id})");
    }
    if kind == Ty::ByteBuffer {
        return format!("%storage{id} = extractvalue %bytes.buffer {value}, 0\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::BufferedReader {
        return format!("%storage{id} = extractvalue %bufio.reader {value}, 0\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::ZipWriter {
        return format!("call void @zip.release(%zip.writer {value})");
    }
    if kind == Ty::CsvReader {
        return format!("%storage{id} = extractvalue %csv.reader {value}, 0, 0\n  call void @buf.drop(%buf %storage{id})\n  %positions{id} = extractvalue %csv.reader {value}, 8\n  call void @buf.drop(%buf %positions{id})");
    }
    if matches!(
        kind,
        Ty::TarReader
            | Ty::TarWriter
            | Ty::Bzip2Reader
            | Ty::LzwReader
            | Ty::LzwWriter
            | Ty::FlateReader(_)
            | Ty::FlateWriter(_)
    ) {
        return format!("%dict{id} = extractvalue %compressed.stream {value}, 1\n  call void @buf.drop(%buf %dict{id})\n  %storage{id} = extractvalue %compressed.stream {value}, 2\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::TabWriter {
        return format!("%storage{id} = extractvalue %tabwriter.writer {value}, 0, 0\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::CsvWriter {
        return format!("%storage{id} = extractvalue %csv.writer {value}, 0, 0\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::BufferedWriter {
        return format!("%storage{id} = extractvalue %bufio.writer {value}, 0\n  call void @buf.drop(%buf %storage{id})");
    }
    if kind == Ty::Logger {
        return format!("%prefix{id} = extractvalue %logger {value}, 0\n  call void @buf.drop(%buf %prefix{id})");
    }
    if kind == Ty::Scanner {
        return format!(
            "%line{id} = extractvalue %scanner {value}, 0\n  call void @buf.drop(%buf %line{id})"
        );
    }
    if matches!(kind, Ty::Conn | Ty::Listener) {
        return format!("call %error @gown.net.Conn.Close(%socket {value})");
    }
    if kind == Ty::File {
        return format!("call %error @gown.os.File.Close(ptr {value})");
    }
    if let Ty::OwnedRecord(record, layout) = kind {
        let mut code = String::new();
        if layout.custom_drop {
            write!(
                code,
                "call void @gown.cleanup.{record}({} {value})\n  ",
                ty(kind)
            )
            .unwrap();
        }
        code.push_str(&drop_fields(kind, value, id));
        code.trim_end().to_owned()
    } else {
        format!("call void @buf.drop(%buf {value})")
    }
}

fn drop_fields(kind: Ty, value: &str, id: usize) -> String {
    let Ty::OwnedRecord(record, layout) = kind else { unreachable!() };
    let mut code = String::new();
    if layout.nested != 0 {
        write!(code,"%children{id} = extractvalue {} {value}, 3\n  call void @nested.drop.{record}(%nested.{record} %children{id})\n  ",ty(kind)).unwrap();
    }
    for i in (0..layout.files).rev() {
        write!(code, "%file{id}.{i} = extractvalue {} {value}, 2, {i}\n  call %error @gown.os.File.Close(ptr %file{id}.{i})\n  ", ty(kind)).unwrap();
    }
    for i in (0..layout.descriptors).rev() {
        write!(code, "%field{id}.{i} = extractvalue {} {value}, 1, {i}\n  call void @buf.drop(%buf %field{id}.{i})\n  ", ty(kind)).unwrap();
    }
    code.trim_end().to_owned()
}

fn alignment(t: Ty) -> usize {
    match t {
        Ty::Float(k) => (k.bits() / 8) as usize,
        Ty::Number(k) | Ty::Array(_, k) | Ty::Record(_, k) => (k.bits() / 8) as usize,
        _ => 8,
    }
}

fn convert(t: Temp, x: &Operand, from: Integer, to: Integer) -> String {
    let mut ir = String::new();
    let v = value(x);
    let (src, dst) = (ty(from.ty()), ty(to.ty()));
    let (low, high) = (to.min() > from.min(), to.max() < from.max());
    if low || high {
        // Unsigned comparison rejects negatives as well when the target
        // starts at zero and its maximum fits the source representation.
        if low && high && to.min() != 0 {
            write!(ir,"%lo.cast{t} = icmp sge {src} {v}, {}\n  %hi.cast{t} = icmp sle {src} {v}, {}\n  %fits.cast{t} = and i1 %lo.cast{t}, %hi.cast{t}\n  ",to.min(),to.max()).unwrap();
        } else if high {
            write!(ir, "%fits.cast{t} = icmp ule {src} {v}, {}\n  ", to.max()).unwrap();
        } else {
            write!(ir, "%fits.cast{t} = icmp sge {src} {v}, 0\n  ").unwrap();
        }
        write!(ir,"br i1 %fits.cast{t}, label %ok.cast{t}, label %bad.cast{t}\nbad.cast{t}:\n  call void @llvm.trap()\n  unreachable\nok.cast{t}:\n  ").unwrap();
    }
    if from.bits() == to.bits() {
        write!(ir, "%t{t} = add {src} {v}, 0").unwrap();
    } else {
        let op = if from.bits() > to.bits() {
            "trunc"
        } else if from.signed() {
            "sext"
        } else {
            "zext"
        };
        write!(ir, "%t{t} = {op} {src} {v} to {dst}").unwrap();
    }
    ir
}

fn divide(t: Temp, op: Op, x: &Operand, y: &Operand, kind: Ty) -> String {
    let (a, b, width) = (value(x), value(y), ty(kind));
    let operation = if matches!(op, Op::Div) { "div" } else { "rem" };
    let mut ir = format!(
        "%zero.div{t} = icmp eq {width} {b}, 0
  br i1 %zero.div{t}, label %bad.div{t}, label %ok.div{t}
bad.div{t}:
  call void @llvm.trap()
  unreachable
ok.div{t}:
  "
    );
    if !kind.integer().signed() {
        write!(ir, "%t{t} = u{operation} {width} {a}, {b}").unwrap();
    } else {
        let min = kind.integer().min();
        // Both sdiv and srem are undefined for MIN / -1. Substituting a
        // divisor of 1 for this pair yields the wrapped quotient and zero.
        write!(
            ir,
            "%min.div{t} = icmp eq {width} {a}, {min}
  %neg.div{t} = icmp eq {width} {b}, -1
  %wrap.div{t} = and i1 %min.div{t}, %neg.div{t}
  %safe.div{t} = select i1 %wrap.div{t}, {width} 1, {width} {b}
  %t{t} = s{operation} {width} {a}, %safe.div{t}"
        )
        .unwrap();
    }
    ir
}

fn shift(t: Temp, op: Op, x: &Operand, y: &Operand, kind: Ty) -> String {
    // LLVM makes an oversized shift poison. Always bound its actual operand,
    // then select zero or the sign bit for a count at or beyond the width.
    let width = ty(kind);
    let bits = kind.integer().bits();
    let signed_right = matches!(op, Op::Shr) && kind.integer().signed();
    let operation = if matches!(op, Op::Shl) {
        "shl"
    } else if signed_right {
        "ashr"
    } else {
        "lshr"
    };
    let arg = value(x);
    let count = value(y);
    let mut ir = format!(
        "%negative.shift{t} = icmp slt i64 {count}, 0
  br i1 %negative.shift{t}, label %bad.shift{t}, label %ok.shift{t}
bad.shift{t}:
  call void @llvm.trap()
  unreachable
ok.shift{t}:
  %fits.shift{t} = icmp ult i64 {count}, {bits}
  %safe.shift{t} = select i1 %fits.shift{t}, i64 {count}, i64 {}\n  ",
        bits - 1
    );
    let n = if bits < 64 {
        write!(
            ir,
            "%small.shift{t} = trunc i64 %safe.shift{t} to {width}\n  "
        )
        .unwrap();
        format!("%small.shift{t}")
    } else {
        format!("%safe.shift{t}")
    };
    if signed_right {
        write!(ir, "%t{t} = {operation} {width} {arg}, {n}").unwrap();
    } else {
        write!(ir, "%raw.shift{t} = {operation} {width} {arg}, {n}\n  %t{t} = select i1 %fits.shift{t}, {width} %raw.shift{t}, {width} 0").unwrap();
    }
    ir
}

fn compute(t: Temp, op: Op, x: &Operand, y: &Operand, kind: Ty) -> String {
    if let Ty::Float(k) = kind {
        return float::compute(t, op, x, y, k);
    }
    let args = format!("{} {}, {}", ty(kind), value(x), value(y));
    let cmp = match op {
        Op::Add => return format!("%t{t} = add {args}"),
        Op::Sub => return format!("%t{t} = sub {args}"),
        Op::Mul => return format!("%t{t} = mul {args}"),
        Op::BitOr => return format!("%t{t} = or {args}"),
        Op::BitXor => return format!("%t{t} = xor {args}"),
        Op::BitAnd => return format!("%t{t} = and {args}"),
        Op::BitClear => {
            return format!(
                "%mask{t} = xor {} {}, -1\n  %t{t} = and {} {}, %mask{t}",
                ty(kind),
                value(y),
                ty(kind),
                value(x)
            )
        }
        Op::Shl | Op::Shr => return shift(t, op, x, y, kind),
        Op::Div | Op::Rem => return divide(t, op, x, y, kind),
        Op::Eq => "eq",
        Op::Ne => "ne",
        Op::Lt if !kind.integer().signed() => "ult",
        Op::Le if !kind.integer().signed() => "ule",
        Op::Gt if !kind.integer().signed() => "ugt",
        Op::Ge if !kind.integer().signed() => "uge",
        Op::Lt => "slt",
        Op::Le => "sle",
        Op::Gt => "sgt",
        Op::Ge => "sge",
    };
    if kind == Ty::Instant {
        // Go's == includes the location and monotonic clock value.
        // Time.Equal uses the selected clock alone.
        let mut code = String::new();
        let join = if matches!(op, Op::Eq) { "and" } else { "or" };
        for i in 0..6 {
            write!(code, "%x{t}.{i} = extractvalue %instant {}, {i}\n  %y{t}.{i} = extractvalue %instant {}, {i}\n  %eq{t}.{i} = icmp {cmp} i64 %x{t}.{i}, %y{t}.{i}\n  ", value(x), value(y)).unwrap();
        }
        return format!("{code}%wall{t} = {join} i1 %eq{t}.0, %eq{t}.1\n  %zone{t} = {join} i1 %eq{t}.2, %eq{t}.3\n  %clock{t} = {join} i1 %eq{t}.4, %eq{t}.5\n  %located{t} = {join} i1 %wall{t}, %zone{t}\n  %cmp{t} = {join} i1 %located{t}, %clock{t}\n  %t{t} = zext i1 %cmp{t} to i64");
    }
    if kind == Ty::Error {
        let join = if matches!(op, Op::Eq) { "and" } else { "or" };
        let mut code = String::new();
        for (i, kind) in ["ptr", "ptr", "i64"].iter().enumerate() {
            write!(code, "%x{t}.{i} = extractvalue %error {}, {i}\n  %y{t}.{i} = extractvalue %error {}, {i}\n  %eq{t}.{i} = icmp {cmp} {kind} %x{t}.{i}, %y{t}.{i}\n  ", value(x),value(y)).unwrap();
        }
        return format!(
            "{code}%either{t} = {join} i1 %eq{t}.0, %eq{t}.1\n  %cmp{t} = {join} i1 %either{t}, %eq{t}.2\n  %t{t} = zext i1 %cmp{t} to i64"
        );
    }
    let mut result = format!("%cmp{t} = icmp {cmp} {args}\n  %t{t} = zext i1 %cmp{t} to i64");
    if matches!(kind, Ty::Channel(_)) {
        for operand in [x, y] {
            write!(
                result,
                "\n  call void @chan.release(ptr {})",
                value(operand)
            )
            .unwrap();
        }
    }
    result
}

fn text_constant(header: &mut String, text: &str, seq: &mut usize) -> String {
    data_constant(header, text.as_bytes(), seq)
}

fn data_constant(header: &mut String, text: &[u8], seq: &mut usize) -> String {
    let name = format!("@.literal{}", *seq);
    *seq += 1;
    let mut bytes = String::new();
    for b in text {
        write!(bytes, "\\{b:02X}").unwrap();
    }
    writeln!(
        header,
        "{name} = private constant [{} x i8] c\"{bytes}\\00\"",
        text.len() + 1
    )
    .unwrap();
    name
}

// Intern one read-only descriptor per binding, shared by all functions.
// The globals are never placed on a local cleanup list.
fn embedded(
    header: &mut String,
    seq: &mut usize,
    kind: Ty,
    files: &crate::frontend::embed::Files,
) -> String {
    let global = format!("@.embed{}", *seq);
    let mut descriptor = |data: &[u8], text: bool| {
        let p = data_constant(header, data, seq);
        let n = data.len();
        let cap = n + usize::from(text);
        format!("%buf {{ ptr {p}, i64 {n}, i64 {cap} }}")
    };
    if let Ty::OwnedRecord(id, _) = kind {
        let mut names = Vec::new();
        let mut data = Vec::new();
        for (name, bytes) in &files.0 {
            names.push(descriptor(name.as_bytes(), true));
            data.push(descriptor(bytes, false));
        }
        let n = names.len();
        for (key, table) in [("names", names), ("data", data)] {
            writeln!(
                header,
                "{global}.{key} = private constant [{n} x %buf] [{}], align 8",
                table.join(", ")
            )
            .unwrap();
        }
        writeln!(header, "{global} = private constant {} {{ %record.{id} zeroinitializer, [0 x %buf] zeroinitializer, [0 x ptr] zeroinitializer, %nested.{id} {{ %buf {{ ptr {global}.names, i64 {n}, i64 {n} }}, %buf {{ ptr {global}.data, i64 {n}, i64 {n} }} }} }}, align 8", ty(kind)).unwrap();
    } else {
        let value = descriptor(&files.0[0].1, kind == Ty::String);
        writeln!(header, "{global} = private constant {value}, align 8").unwrap();
    }
    global
}

fn static_text(header: &mut String, text: &str, seq: &mut usize) -> String {
    let name = text_constant(header, text, seq);
    writeln!(
        header,
        "{name}.buf = private constant %buf {{ptr {name}, i64 {}, i64 {}}}, align 8",
        text.len(),
        text.len() + 1
    )
    .unwrap();
    format!("{name}.buf")
}

pub(crate) fn module(program: &Program, options: Options) -> String {
    with_sources(program, options, &[])
}
pub(crate) fn with_sources(
    program: &Program,
    options: Options,
    sources: &[(&str, &str)],
) -> String {
    let fs = program.functions.as_slice();
    let helper_calls = test_helpers::Calls::new(program);
    let mut lines = debug::Lines::new(sources);
    let abi = BoolAbi::new(fs, options.target);
    let c_names = fs
        .iter()
        .filter(|f| f.linkage != Linkage::Internal)
        .map(|f| f.name.as_str())
        .collect::<std::collections::HashSet<_>>();
    let mut header=String::from(match options.target{
        Target::Host=>"; Gown host module\n",
        Target::CortexM4=>"target datalayout = \"e-m:e-p:32:32-Fi8-i64:64-v128:64:128-a:0:32-n32-S64\"\ntarget triple = \"thumbv7em-unknown-none-eabi\"\n",
    });
    // Let the target lay out each integer struct, including tail padding.
    let mut records = std::collections::BTreeMap::new();
    let mut collections = std::collections::BTreeMap::new();
    let mut maps = std::collections::BTreeMap::new();
    let sync_maps = fs
        .iter()
        .any(|f| f.locals.iter().any(|l| l.ty == Ty::SyncMap));
    let grouped = sync_maps || maps::grouped(fs);
    if sync_maps {
        let map = crate::maps::Map::COUNTS;
        maps.insert(maps::symbol(map), map);
    }
    for f in fs {
        let discarded = f.code.iter().filter_map(|i| {
            if let Action::Discard(_, t @ Ty::Map(_)) = i.op {
                Some(t)
            } else {
                None
            }
        });
        for kind in f
            .ret
            .iter()
            .copied()
            .chain(f.locals.iter().map(|l| l.ty))
            .chain(discarded)
        {
            let kind = if let Ty::Map(m) = kind {
                maps.entry(maps::symbol(m)).or_insert(m);
                m.item.ty()
            } else {
                kind
            };
            let kind = if let Ty::Owners(k, _) = kind {
                collections
                    .entry(owners::symbol(k))
                    .or_insert((k, f.record_fields.as_ref()));
                k.ty()
            } else if let Ty::Channel(c) = kind {
                c.message.ty()
            } else {
                kind
            };
            if let Some(id) = kind.record_id() {
                records.entry(id).or_insert(f.record_fields.as_ref());
            }
        }
        for inst in &f.code {
            if let Action::NewOwners(_, k, ..)
            | Action::PushOwner(_, k, ..)
            | Action::Discard(_, Ty::Owners(k, _)) = inst.op
            {
                collections
                    .entry(owners::symbol(k))
                    .or_insert((k, f.record_fields.as_ref()));
                if let Some(id) = k.ty().record_id() {
                    records.entry(id).or_insert(f.record_fields.as_ref());
                }
            }
            if let Action::MakeChannel(_, _, m) = inst.op {
                if let Some(id) = m.ty().record_id() {
                    records.entry(id).or_insert(f.record_fields.as_ref());
                }
            }
        }
    }
    // A parent can be the only type that appears directly in a body.
    let mut pending = records.keys().copied().collect::<Vec<_>>();
    while let Some(id) = pending.pop() {
        let table = records[&id];
        for child in &table[id].nested {
            if let Ty::Owners(k, None) = child {
                collections.entry(owners::symbol(*k)).or_insert((*k, table));
                // A record can be present only through a slice field.
                // Its own nested drop and clone helpers are still needed.
                if let Some(inner) = k.ty().record_id() {
                    if records.insert(inner, table).is_none() {
                        pending.push(inner);
                    }
                }
                continue;
            }
            let inner = child.record_id().unwrap();
            if records.insert(inner, table).is_none() {
                pending.push(inner);
            }
        }
    }
    let mut nested_helpers = String::new();
    for (id, table) in records {
        let info = &table[id];
        if info.owned && !info.nested.is_empty() {
            let fields = info
                .nested
                .iter()
                .map(|&k| ty(k))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(nested_helpers,"%nested.{id} = type {{ {fields} }}\ndefine internal void @nested.drop.{id}(%nested.{id} %owner) {{\nentry:").unwrap();
            for (i, &child) in info.nested.iter().enumerate().rev() {
                if !child.needs_release() {
                    continue;
                }
                let v = format!("%child{i}");
                writeln!(
                    nested_helpers,
                    "  {v} = extractvalue %nested.{id} %owner, {i}\n  {}",
                    drop_value(child, &v, i)
                )
                .unwrap();
            }
            nested_helpers.push_str("  ret void\n}\n");
        }
        let members = match &info.native {
            Some(c) => c.members.iter().copied().map(ty).collect::<Vec<_>>(),
            None => {
                let mut members = info.integers.iter().map(|w| ty(w.ty())).collect::<Vec<_>>();
                if !info.owned {
                    members.extend(info.nested.iter().copied().map(ty));
                }
                members
            }
        }
        .join(", ");
        writeln!(header, "%record.{id} = type {{ {members} }}").unwrap();
    }
    header.push_str("%error = type { ptr, ptr, i64 }\ndeclare void @llvm.trap()\n");
    header.push_str("%instant = type { i64, i64, i64, i64, i64, i64 }\n");
    let calls = |target: &str| {
        fs.iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(&i.op,Action::Call(_,name,_) if name == target))
    };
    if calls("internal.testStoppedTB") {
        // TB is sealed. Its first slot points to the borrowed testing.T.
        header.push_str("define internal i64 @gown.internal.testStoppedTB(ptr %tb) {\n  %state = load ptr, ptr %tb, align 8\n  %flag = call i64 @gown.testing.testStopped(ptr %state)\n  ret i64 %flag\n}\n");
    }
    let stdout = calls("internal.writeStdout");
    if stdout
        || fs.iter().flat_map(|f| &f.code).any(|i| {
            matches!(
                i.op,
                Action::Print(..)
                    | Action::PrintError(_)
                    | Action::PrintString(_)
                    | Action::Text(_)
            )
        })
    {
        header.push_str("declare i32 @printf(ptr, ...)\ndeclare i32 @puts(ptr)\n@.decimal = private constant [6 x i8] c\"%lld\\0A\\00\"\n@.unsigned = private constant [6 x i8] c\"%llu\\0A\\00\"\n");
    }

    if fs
        .iter()
        .flat_map(|f| &f.code)
        .any(|i| matches!(i.op, Action::Print(_, Ty::Float(_))))
    {
        header.push_str(float::FORMATS);
    }
    let uses = |kind| {
        fs.iter()
            .any(|f| f.ret.contains(&kind) || f.locals.iter().any(|l| l.ty == kind))
    };
    let http_server = uses(Ty::Server) || calls("http.NewServer");
    let network = http_server
        || uses(Ty::Conn)
        || uses(Ty::Listener)
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|inst| matches!(&inst.op,Action::Call(_,name,_) if name.starts_with("net.")));
    let files = calls("os.Open")
        || calls("os.ReadFile")
        || uses(Ty::File)
        || fs.iter().any(|f| {
            f.ret
                .iter()
                .copied()
                .chain(f.locals.iter().map(|l| l.ty))
                .any(|ty| matches!(ty, Ty::OwnedRecord(_, layout) if layout.files > 0))
        });
    let readers = uses(Ty::READER);
    let byte_buffers =
        uses(Ty::ByteBuffer) || calls("bytes.NewBuffer") || calls("bytes.NewBufferString");
    let scanners = uses(Ty::Scanner) || calls("bufio.NewScanner");
    let sql = uses(Ty::Database)
        || uses(Ty::SqlResult)
        || calls("sql.OpenTest")
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::NoRows(_)));
    let bzip_errors =
        calls("bzip2.corrupt") || calls("errors.As.bzip2") || calls("bzip2.StructuralError.Error");
    let strings = bzip_errors || network || uses(Ty::DecodeError) || grouped || files || sql || scanners || fs.iter().any(|f| f.ret.contains(&Ty::String)
        || f.locals.iter().any(|l| l.ty == Ty::String || matches!(l.ty, Ty::OwnedRecord(_, layout) if layout.descriptors != 0))
        || f.code.iter().any(|i| matches!(i.op,Action::OwnedText(..))
            || matches!(&i.op, Action::Call(_,_,args) if args.iter().any(|a| matches!(a,Argument::StaticString(_))))));
    let timed = network || uses(Ty::Timer) || uses(Ty::Ticker) || uses(Ty::Context) || uses(Ty::Cancel) || uses(Ty::CancelCause) || fs.iter().flat_map(|f| &f.code).any(|i| {
        matches!(&i.op, Action::Call(_, name, _) if name.starts_with("time.") || name.starts_with("context.")) ||
        matches!(i.op, Action::ContextError(..) | Action::AfterFunc(..))
    });
    let channels = timed
        || fs.iter().any(|f| {
            f.code.iter().any(|i| {
                matches!(
                    i.op,
                    Action::MakeChannel(..)
                        | Action::Send(..)
                        | Action::Receive(..)
                        | Action::CloseChannel(_)
                        | Action::Select(..)
                )
            }) || f
                .ret
                .iter()
                .chain(f.locals.iter().map(|l| &l.ty))
                .any(|ty| matches!(ty, Ty::Channel(_)))
        });
    let workers = tasks::targets(fs);
    let callbacks = tasks::callbacks(fs);
    let pool = options.pool_tasks && !workers.is_empty();
    let dynamic = fs.iter().any(defer::needed);
    if strings
        || !collections.is_empty()
        || dynamic
        || !workers.is_empty()
        || channels
        || fs.iter().any(|f| {
            f.ret.iter().any(|t| t.needs_alloc())
                || f.locals.iter().any(|l| l.ty.needs_alloc())
                || f.code.iter().any(|i| {
                    matches!(
                        i.op,
                        Action::Make(..)
                            | Action::ByteLiteral(..)
                            | Action::Append(..)
                            | Action::CheckByte(_)
                    ) || matches!(i.op, Action::Discard(_, kind) if kind.needs_alloc())
                })
        })
    {
        let runtime = include_str!("buffer.ll");
        if options.external_allocator {
            header.push_str(
                &runtime
                    .replace("@calloc(", "@gown_alloc_zeroed(")
                    .replace("@realloc(", "@gown_resize(")
                    .replace("@free(", "@gown_release("),
            );
        } else {
            header.push_str(runtime)
        }
    }
    if calls("internal.finishInts") || calls("internal.checkSlice") {
        header.push_str(include_str!("slice-owner.ll"));
    }
    header.push_str(&nested_helpers);
    if grouped || !collections.is_empty() {
        let source = include_str!("owners.ll");
        if options.external_allocator {
            header.push_str(&source.replace("@realloc(", "@gown_resize("));
        } else {
            header.push_str(source);
        }
        // A zero-valued field may be the only mention of a nested slice.
        // Its recursive cleanup and clone still need the row helpers.
        use crate::OwnedItem;
        for (outer, row) in [
            (OwnedItem::StringSlice, OwnedItem::Text),
            (OwnedItem::ByteSlices, OwnedItem::Buffer(Element::Byte)),
        ] {
            if let Some(&(_, info)) = collections.get(&owners::symbol(outer)) {
                collections
                    .entry(owners::symbol(row))
                    .or_insert((row, info));
            }
        }
        for (k, info) in collections.into_values() {
            owners::helpers(&mut header, k, info);
        }
    }
    if calls("internal.rangeField") {
        unicode::categories(&mut header);
    }
    if calls("internal.caseRange") {
        header.push_str(include_str!("unicode.ll"));
    }
    // The internal ABI already transports floats as their IEEE integer bits.
    // math.FloatNbits and math.FloatNfrombits change the type, never the value.
    for width in [32, 64] {
        if calls(&format!("internal.bits{width}")) {
            writeln!(header, "define internal i{width} @gown.internal.bits{width}(i{width} %x) {{ ret i{width} %x }}").unwrap();
        }
    }
    if calls("internal.list.newIdentity") {
        header.push_str(include_str!("list-identity.ll"));
    }
    if calls("internal.maphash.seedWord") {
        header.push_str(if cfg!(windows) {
            include_str!("maphash-seed-windows.ll")
        } else {
            include_str!("maphash-seed-posix.ll")
        });
    }
    if calls("internal.maphash.checkSeed") {
        header.push_str(
            "define internal void @gown.internal.maphash.checkSeed(i64 %seed) {
  %ok = icmp ne i64 %seed, 0
  br i1 %ok, label %done, label %invalid
invalid:
  call void @llvm.trap()
  unreachable
done:
  ret void
}\n",
        );
    }
    if calls("internal.checkDivisor") {
        header.push_str(
            "define internal void @gown.internal.checkDivisor(i64 %hi, i64 %divisor) {
  %fits = icmp ult i64 %hi, %divisor
  br i1 %fits, label %done, label %invalid
invalid:
  call void @llvm.trap()
  unreachable
done:
  ret void
}\n",
        );
    }
    if calls("internal.readDecimal")
        || calls("internal.decimalPower")
        || calls("internal.printDecimal")
    {
        float::powers(&mut header);
        let lib = include_str!("decimal.ll");
        if cfg!(windows) {
            header.push_str(&lib.replace("@snprintf(", "@_snprintf("));
        } else {
            header.push_str(lib);
        }
    }
    if dynamic {
        header.push_str(include_str!("defer.ll"));
    }
    if network {
        header.push_str("%socket = type { i64, i64, i64 }\n");
    }
    let owned_zones = zoneinfo::uses_owned_data(fs);
    if !workers.is_empty() {
        tasks::runtime(
            &mut header,
            fs,
            &workers,
            &abi,
            pool,
            owned_zones,
            &callbacks,
        );
        if !callbacks.is_empty() {
            afterfunc::runtime(&mut header, pool, owned_zones);
        }
    }
    let yield_fn = if cfg!(windows) {
        "SwitchToThread"
    } else {
        "sched_yield"
    };
    let conditions = uses(Ty::Cond)
        || uses(Ty::CondLocker)
        || calls("sync.NewCond")
        || calls("sync.newReadCond")
        || calls("sync.newLinkedCond");
    let locks = conditions || uses(Ty::Mutex) || uses(Ty::RwMutex) || uses(Ty::ReadLocker);
    let wrappers = calls("sync.onceNew");
    if calls("internal.testing.invokeCleanup") {
        if !wrappers {
            header.push_str(include_str!("oncefunc.ll"));
        }
        header.push_str(include_str!("test_cleanup.ll"));
    }
    let values = uses(Ty::Atomic(crate::atomic::Atomic::Value));
    if values {
        header.push_str(include_str!("atomic_value.ll"));
    }
    let pointers = uses(Ty::Atomic(crate::atomic::Atomic::Pointer));
    if pointers {
        header.push_str(include_str!("atomic_pointer.ll"));
    }
    let atomics = values
        || pointers
        || crate::atomic::Atomic::SCALARS
            .into_iter()
            .any(|v| uses(Ty::Atomic(v)));
    if atomics
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(&i.op,Action::Call(_,n,_) if n.starts_with("atomic.")))
    {
        atomic::library(&mut header, calls);
    }
    if atomics
        || uses(Ty::WaitGroup)
        || sync_maps
        || uses(Ty::SyncPool)
        || locks
        || uses(Ty::Once)
        || wrappers
    {
        if !channels {
            writeln!(header, "declare i32 @{yield_fn}()").unwrap();
        }
        let wait = if pool { "gown_task_pause" } else { yield_fn };
        header.push_str(&include_str!("sync.ll").replace("HOST_YIELD", wait));
        if uses(Ty::SyncPool) {
            header.push_str(include_str!("pool.ll"));
        }
        if uses(Ty::WaitGroup) {
            header.push_str(&include_str!("group.ll").replace("HOST_YIELD", wait));
        }
        if uses(Ty::Once) || wrappers {
            header.push_str(&include_str!("once.ll").replace("HOST_YIELD", wait));
        }
        if wrappers {
            header.push_str(include_str!("oncefunc.ll"));
            oncefunc::wrappers(&mut header, fs, &abi);
        }
        if conditions {
            header.push_str(&include_str!("cond.ll").replace("HOST_YIELD", wait));
        }
        if locks {
            header.push_str(&include_str!("mutex.ll").replace("HOST_YIELD", wait));
        }
    }
    if channels {
        let operations = if pool
            || timed
            || fs
                .iter()
                .flat_map(|f| &f.code)
                .any(|i| matches!(i.op, Action::Select(..)))
        {
            include_str!("select.ll")
        } else {
            include_str!("blocking.ll")
        };
        let channel = include_str!("channel.ll")
            .replace("MAX_CHANNEL_WORDS", &crate::Channel::MAX_WORDS.to_string());
        header.push_str(&tasks::communication(&channel, pool, yield_fn));
        header.push_str(&tasks::communication(operations, pool, yield_fn));
        if timed {
            let change = if callbacks.is_empty() {
                ""
            } else {
                afterfunc::CHANGE
            };
            header.push_str(include_str!("context.ll"));
            if calls("internal.testing.testContext") {
                header.push_str(include_str!("test_context.ll"));
            }
            header.push_str(&include_str!("time.ll").replace("  ; CHANGE_CALLBACK", change));
            if cfg!(windows) {
                header.push_str(include_str!("clock-windows.ll"));
            } else {
                let monotonic = if cfg!(target_os = "macos") { "6" } else { "1" };
                header.push_str(&include_str!("clock-posix.ll").replace("MONOTONIC", monotonic));
            }
        } else {
            header.push_str(include_str!("no-clock.ll"));
        }
    }
    let chunks = calls("internal.checkChunk") || calls("internal.chunkView");
    if chunks
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::Slice(..)))
    {
        header.push_str(include_str!("slice.ll"));
        if chunks {
            header.push_str(include_str!("slice-chunk.ll"));
        }
        if strings {
            header.push_str(include_str!("text_slice.ll"));
        }
    }
    if calls("internal.copyInt") || calls("internal.copyByte") {
        header.push_str(include_str!("copy.ll"));
    }
    if byte_buffers {
        header.push_str(include_str!("bytes.ll"));
    }
    if !maps.is_empty() {
        let api = sync_maps
            || fs
                .iter()
                .flat_map(|f| &f.code)
                .any(|i| matches!(&i.op,Action::Call(_,name,_) if name.starts_with("maps.")));
        if grouped {
            header.push_str(include_str!("map_groups.ll"));
            for m in maps.into_values() {
                maps::helpers(&mut header, m);
            }
            if api {
                header.push_str(&maps::library(abi.result));
                if sync_maps {
                    header.push_str(&maps::sync_library());
                }
            }
        } else {
            header.push_str(include_str!("map.ll"));
            header.push_str("define internal void @map.drop.i64(%buf %v) { call void @buf.drop(%buf %v) ret void }\n");
            if api {
                header.push_str(&include_str!("maps.ll").replace("PREDICATE_RESULT", abi.result));
            }
        }
    }
    if strings {
        header.push_str(include_str!("string.ll"));
        if fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::PrintString(_)))
        {
            header.push_str(include_str!("print_text.ll"));
        }
    }
    if files
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::FileError(..)))
    {
        header
            .push_str("@.file_closed = private constant [20 x i8] c\"file already closed\\00\"\n");
        header.push_str("@.not_found = private constant [15 x i8] c\"file not found\\00\"\n");
        header.push_str("@.permission = private constant [18 x i8] c\"permission denied\\00\"\n");
        header.push_str("@.exists = private constant [20 x i8] c\"file already exists\\00\"\n");
        header.push_str("@.invalid = private constant [17 x i8] c\"invalid argument\\00\"\n");
    }
    if network
        || files
        || readers
        || byte_buffers
        || fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::EndOfFile(_)))
    {
        header.push_str("@.eof = private constant [4 x i8] c\"EOF\\00\"\n");
    }
    // Equal messages must retain separate package error identities.
    for kind in [PathKind::Slash, PathKind::Host] {
        if fs
            .iter()
            .flat_map(|f| &f.code)
            .any(|i| matches!(i.op, Action::BadPattern(_, k) if k == kind))
        {
            writeln!(
                header,
                "{} = private constant [24 x i8] c\"syntax error in pattern\\00\"",
                pattern_error(kind)
            )
            .unwrap();
        }
    }
    if fs.iter().any(|f| f.name == "http.matchRoute") {
        header.push_str(include_str!("http.ll"));
        if calls("http.ServeMux.Handle") {
            header.push_str(include_str!("http-files.ll"));
        }
        if http_server {
            header.push_str(include_str!("server.ll"));
        }
    }

    if sql {
        header.push_str(include_str!("sql.ll"));
    }
    let mut cursor_type = false;
    for (package, kind, text) in [
        ("bytes", Ty::BytesReader, "0"),
        ("strings", Ty::StringReader, "1"),
    ] {
        if uses(kind) || calls(&format!("{package}.NewReader")) {
            if !cursor_type {
                header.push_str("%cursor = type { %buf, i64, i64 }\n");
                cursor_type = true;
            }
            header.push_str(
                &include_str!("reader.ll")
                    .replace("PKG", package)
                    .replace("IS_TEXT", text),
            );
        }
    }
    if uses(Ty::MultiReader)
        || uses(Ty::MultiWriter)
        || calls("io.MultiReader")
        || calls("io.MultiWriter")
    {
        header.push_str(include_str!("multi.ll"));
    }
    if uses(Ty::OffsetWriter) || calls("io.NewOffsetWriter") {
        header.push_str(include_str!("offset.ll"));
    }
    if uses(Ty::SectionReader) || calls("io.NewSectionReader") {
        header.push_str(include_str!("section.ll"));
    }
    let copy_n = calls("bytes.copyN");
    if uses(Ty::NopReader(false))
        || uses(Ty::NopReader(true))
        || calls("io.NopCloser")
        || calls("internal.nopWithWriterTo")
    {
        header.push_str(include_str!("io-nop.ll"));
    }
    if uses(Ty::StreamReader) || calls("io.LimitReader") || calls("io.TeeReader") || copy_n {
        header.push_str(include_str!("io-reader.ll"));
        if copy_n {
            header.push_str(include_str!("copy-n.ll"));
        }
    }
    let csv_reader = uses(Ty::CsvReader) || calls("csv.NewReader");
    if csv_reader
        || uses(Ty::BufferedReader)
        || calls("bufio.NewReader")
        || calls("bufio.NewReaderSize")
        || calls("internal.bufferDirect")
        || calls("internal.bufferDirectSize")
    {
        header.push_str(include_str!("bufio-reader.ll"));
    }
    if csv_reader {
        header.push_str(include_str!("csv-reader.ll"));
    }
    let csv_writer = uses(Ty::CsvWriter) || calls("csv.NewWriter");
    if csv_writer
        || uses(Ty::BufferedWriter)
        || calls("bufio.NewWriter")
        || calls("bufio.NewWriterSize")
    {
        header.push_str(include_str!("bufio-writer.ll"));
    }
    if csv_writer {
        header.push_str(include_str!("csv-writer.ll"));
    }
    let lzw = uses(Ty::LzwReader)
        || uses(Ty::LzwWriter)
        || calls("lzw.NewWriter")
        || calls("lzw.NewReader");
    let flate = uses(Ty::FlateReader(Framing::Raw))
        || calls("flate.NewReader")
        || calls("flate.NewReaderDict");
    let deflate = uses(Ty::FlateWriter(Framing::Raw))
        || calls("flate.NewWriter")
        || calls("flate.NewWriterDict");
    let zlib = uses(Ty::FlateReader(Framing::Zlib))
        || uses(Ty::FlateWriter(Framing::Zlib))
        || calls("zlib.NewReader")
        || calls("zlib.NewReaderDict")
        || calls("zlib.NewWriter")
        || calls("zlib.NewWriterLevel")
        || calls("zlib.NewWriterLevelDict");
    let gzip = uses(Ty::FlateReader(Framing::Gzip))
        || uses(Ty::FlateWriter(Framing::Gzip))
        || calls("gzip.NewReader")
        || calls("gzip.NewWriter")
        || calls("gzip.NewWriterLevel");
    let bzip = uses(Ty::Bzip2Reader) || calls("bzip2.NewReader");
    let tar = uses(Ty::TarReader)
        || uses(Ty::TarWriter)
        || calls("tar.NewReader")
        || calls("tar.NewWriter");
    if tar || bzip || lzw || flate || deflate || zlib || gzip {
        header.push_str("%compressed.stream = type { ptr, %buf, %buf, %error, %error }\n");
    }
    if uses(Ty::ZipWriter) || uses(Ty::ZipEntry) || calls("zip.NewWriter") {
        // Resolve both nominal layouts from the bundled Gown signatures.
        let init = fs
            .iter()
            .find(|f| f.name == "zip.initWriter")
            .expect("bundled zip.initWriter");
        let create = fs
            .iter()
            .find(|f| f.name == "zip.createHeader")
            .expect("bundled zip.createHeader");
        header.push_str(
            &include_str!("zip-writer.ll")
                .replace("WRITER_STATE", &result_type(&init.ret))
                .replace("FILE_HEADER", &ty(create.locals[3].ty)),
        );
    }
    if tar {
        // The record number depends on the full import graph.
        let next = fs
            .iter()
            .find(|f| f.name == "tar.next")
            .expect("bundled tar.next");
        header.push_str(&include_str!("tar.ll").replace("NEXT_RESULT", &result_type(&next.ret)));
    }
    if bzip {
        header.push_str(include_str!("bzip2.ll"));
    }
    if lzw {
        header.push_str(include_str!("lzw.ll"));
    }
    if flate {
        header.push_str(include_str!("flate-reader.ll"));
    }
    if deflate || zlib || gzip {
        header.push_str(include_str!("compressed.ll"));
    }
    if deflate {
        header.push_str(include_str!("flate-writer.ll"));
    }
    for (needed, format, constructors) in [
        (zlib, Framing::Zlib, include_str!("zlib.ll")),
        (gzip, Framing::Gzip, include_str!("gzip.ll")),
    ] {
        if needed {
            header.push_str(constructors);
            header.push_str(
                &include_str!("framed.ll")
                    .replace("READER", format.reader())
                    .replace("PKG", format.package()),
            );
        }
    }
    if uses(Ty::TabWriter) || calls("tabwriter.NewWriter") {
        header.push_str(include_str!("tabwriter.ll"));
    }
    if uses(Ty::GobEncoder)
        || uses(Ty::GobDecoder)
        || calls("gob.NewEncoder")
        || calls("gob.NewDecoder")
    {
        // Gob handles point at the original borrowed interface. Load that pointer
        // only when invoking a checked Gown operation, never copy the endpoint.
        for (receiver, method, operation) in [
            ("Encoder", "Encode", "encode"),
            ("Decoder", "Decode", "decode"),
        ] {
            if calls(&format!("gob.New{receiver}")) {
                writeln!(header, "define internal ptr @gown.gob.New{receiver}(ptr %stream) {{\n  ret ptr %stream\n}}").unwrap();
            }
            for (_, suffix) in crate::GOB_VALUES {
                let name = format!("gob.{receiver}.{method}{suffix}");
                if calls(&name) {
                    writeln!(header, "define internal %error @gown.{name}(ptr %owner, ptr %arg) {{\n  %stream = load ptr, ptr %owner\n  %err = call %error @gown.gob.{operation}{suffix}(ptr %stream, ptr %arg)\n  ret %error %err\n}}").unwrap();
                }
            }
        }
    }
    if uses(Ty::Logger) || calls("log.New") {
        header.push_str(include_str!("logger.ll"));
    }
    if calls("internal.rawEnv") {
        header.push_str(if cfg!(windows) {
            include_str!("env-windows.ll")
        } else {
            include_str!("env-posix.ll")
        });
    }
    if calls("internal.dosDevice") {
        header.push_str(if cfg!(windows) {
            include_str!("filepath-windows.ll")
        } else {
            "define internal i64 @gown.internal.dosDevice(ptr %data) { ret i64 0 }\n"
        });
    }
    if calls("internal.standardError") {
        let (decl, write) = if cfg!(windows) {
            ("declare i32 @_write(i32, ptr, i32)", "%size = trunc i64 %len to i32\n  %count = call i32 @_write(i32 2, ptr %p, i32 %size)\n  %n = sext i32 %count to i64")
        } else {
            (
                "declare i64 @write(i32, ptr, i64)",
                "%n = call i64 @write(i32 2, ptr %p, i64 %len)",
            )
        };
        header.push_str(
            &include_str!("log-default.ll")
                .replace("WRITE_DECL", decl)
                .replace("WRITE_CALL", write),
        );
    }
    if uses(Ty::HexDumper) || calls("hex.Dumper") {
        header.push_str(include_str!("hex-dumper.ll"));
    }
    if uses(Ty::CodecWriter(crate::Codec::Hex))
        || uses(Ty::CodecReader(crate::Codec::Hex))
        || calls("hex.NewEncoder")
        || calls("hex.NewDecoder")
    {
        header.push_str(include_str!("hex-stream.ll"));
    }
    for codec in [
        crate::Codec::Ascii85,
        crate::Codec::Base32,
        crate::Codec::Base64,
    ] {
        let package = codec.package();
        if uses(Ty::CodecWriter(codec))
            || uses(Ty::CodecReader(codec))
            || calls(&format!("{package}.NewEncoder"))
            || calls(&format!("{package}.NewDecoder"))
        {
            let selectable = codec != crate::Codec::Ascii85;
            header.push_str(
                &include_str!("block-stream.ll")
                    .replace("CODEC", package)
                    .replace(
                        "ALPHABET_PARAM",
                        if selectable { "i64 %variant, " } else { "" },
                    )
                    .replace(
                        "INITIAL_ALPHABET",
                        if selectable { "%variant" } else { "0" },
                    )
                    .replace(
                        "READ_STATE",
                        if codec == crate::Codec::Base32 {
                            "ptr %ended, "
                        } else {
                            ""
                        },
                    ),
            );
        }
    }
    if scanners {
        header.push_str(include_str!("scanner.ll"));
    }
    if files {
        let accessor = match std::env::consts::OS {
            "macos" => "__error",
            "windows" => "_errno",
            _ => "__errno_location",
        };
        // O_WRONLY | O_CREAT | O_TRUNC. Use binary, non-inheritable
        // descriptors in the Windows CRT and preserve its read-only bit.
        let (open, attach, close, flags, permissions) = if cfg!(windows) {
            (
                "_open",
                "_fdopen",
                "_close",
                "33665",
                "%writable = and i32 %perm, 128\n  %permissions = or i32 %writable, 256",
            )
        } else {
            (
                "open",
                "fdopen",
                "close",
                if cfg!(target_os = "macos") {
                    "1537"
                } else {
                    "577"
                },
                "%permissions = and i32 %perm, 511",
            )
        };
        header.push_str(
            &concat!(include_str!("file.ll"), "\n", include_str!("write-file.ll"))
                .replace("HOST_ERRNO", accessor)
                .replace(
                    "HOST_CLEAR_ERROR",
                    if cfg!(windows) {
                        "call i32 @_set_doserrno(i32 0)"
                    } else {
                        ""
                    },
                )
                .replace(
                    "HOST_FILE_ERRORS",
                    if cfg!(windows) {
                        include_str!("file-error-windows.ll")
                    } else {
                        include_str!("file-error-posix.ll")
                    },
                )
                .replace("HOST_OPEN", open)
                .replace("HOST_FDOPEN", attach)
                .replace("HOST_CLOSE", close)
                .replace("HOST_FLAGS", flags)
                .replace("HOST_PERMISSIONS", permissions),
        );
        if calls("os.ReadFile") {
            header.push_str(include_str!("read-file.ll"));
        }
    }
    if network {
        let pause = if pool {
            "declare i32 @gown_task_try_pause()\ndefine i32 @gown_net_pause() {\n  %b = call i32 @gown_task_try_pause()\n  ret i32 %b\n}"
        } else {
            "define i32 @gown_net_pause() { ret i32 0 }"
        };
        header.push_str(&include_str!("net.ll").replace("HOST_PAUSE", pause));
    }
    let mut text_seq = 0;
    let lookup = calls("time.tzByte") || calls("time.tzLength");
    if lookup || program.embed_tzdata {
        zoneinfo::emit(&mut header, program, &mut text_seq, owned_zones, lookup);
    }
    for &(package, field, message) in crate::mir::PACKAGE_ERRORS {
        let name = format!("internal.{package}.{field}");
        if calls(&name) {
            let text = text_constant(&mut header, message, &mut text_seq);
            writeln!(header, "define internal %error @gown.{name}() {{ ret %error {{ ptr {text}, ptr null, i64 0 }} }}").unwrap();
        }
    }
    if bzip_errors {
        let entries = BZIP2_ERRORS
            .iter()
            .map(|(_, message)| {
                let id = text_constant(&mut header, message, &mut text_seq);
                format!("{{ ptr, i64 }} {{ ptr {id}, i64 {} }}", message.len())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let count = BZIP2_ERRORS.len();
        writeln!(
            header,
            "@bzip2.messages = private constant [{count} x {{ ptr, i64 }}] [{entries}]"
        )
        .unwrap();
        header.push_str(&include_str!("bzip2-error.ll").replace("COUNT", &count.to_string()));
    }
    let mut invalid_hex = None;
    for codec in [
        crate::Codec::Ascii85,
        crate::Codec::Base32,
        crate::Codec::Base64,
        crate::Codec::Flate,
        crate::Codec::Hex,
    ] {
        let name = codec.package();
        if calls(&format!("{name}.corrupt")) || calls(&format!("errors.As.{name}")) {
            let cause = if codec == crate::Codec::Hex {
                let id = text_constant(&mut header, "encoding/hex: invalid byte: ", &mut text_seq);
                invalid_hex = Some(id.clone());
                id
            } else if codec == crate::Codec::Flate {
                text_constant(
                    &mut header,
                    "flate: corrupt input before offset ",
                    &mut text_seq,
                )
            } else {
                text_constant(
                    &mut header,
                    &format!("illegal {name} data at input byte "),
                    &mut text_seq,
                )
            };
            header.push_str(
                &include_str!("codec-error.ll")
                    .replace("CODEC", name)
                    .replace("CAUSE", &cause),
            );
        }
    }
    if uses(Ty::DecodeError) {
        header.push_str(include_str!("decode-error.ll"));
    }
    if stdout {
        header.push_str(include_str!("stdout.ll"));
    }
    if calls("json.issue")
        || calls("errors.Is")
        || calls("errors.New")
        || calls("errors.Unwrap")
        || calls("fmt.Errorf")
    {
        header.push_str(include_str!("error.ll"));
    }
    if fs
        .iter()
        .flat_map(|f| &f.code)
        .any(|i| matches!(i.op, Action::PrintError(_)))
    {
        let printer = include_str!("print-error.ll");
        if let Some(cause) = invalid_hex {
            header.push_str(include_str!("hex-print.ll"));
            header.push_str(&printer.replace(
                "; CODEC_FORMAT",
                &format!(
                    r#"%hex = icmp eq ptr %cause, {cause}
  br i1 %hex, label %invalidByte, label %positioned
invalidByte:
  call void @hex.print(ptr %context, i64 %offset)
  ret void
positioned:"#
                ),
            ));
        } else {
            header.push_str(printer);
        }
    }

    // Literal-only maps cannot cross a C boundary. Intern equal UTF-8 keys
    // once across the entire module, including all its internal functions.
    let mut assets = std::collections::HashMap::new();
    let mut keys = std::collections::HashMap::new();

    let mut issues = issues::Issues::default();
    let mut out = String::new();
    let mut seq = 0;
    for f in fs {
        if f.linkage == Linkage::Import {
            writeln!(header, "declare {}", signature(f, &abi)).unwrap();
            continue;
        }
        // The freestanding ABI forbids foreign exceptions crossing a Gown
        // frame. Otherwise an indirect call can pull in an ARM unwinder.
        let attrs = if options.target == Target::CortexM4 {
            " nounwind"
        } else {
            ""
        };
        if f.is_cleanup {
            out.push_str(&cleanup_wrapper(f, attrs));
        }
        let info = lines.begin(f);
        writeln!(
            out,
            "\ndefine {}{attrs}{info} {{\nentry:",
            signature(f, &abi)
        )
        .unwrap();
        let mut addr = Vec::new();
        for (i, l) in f.locals.iter().enumerate() {
            if l.mode == Mode::Value && !matches!(l.ty, Ty::Callback(..)) {
                let t = ty(l.ty);
                writeln!(out, "  %s{i} = alloca {t}, align 8").unwrap();
                if i < f.params {
                    if l.ty == Ty::Bool && abi.takes_i1(&f.name) {
                        writeln!(out, "  %arg{i} = zext i1 %a{i} to i64").unwrap();
                        writeln!(out, "  store i64 %arg{i}, ptr %s{i}, align 8").unwrap();
                    } else {
                        writeln!(out, "  store {t} %a{i}, ptr %s{i}, align 8").unwrap();
                    }
                }
                addr.push(format!("%s{i}"));
            } else {
                addr.push(format!("%a{i}"))
            }
        }
        let stack = defer::needed(f);
        if stack {
            writeln!(
                out,
                "  %deferred = alloca ptr, align 8\n  store ptr null, ptr %deferred, align 8"
            )
            .unwrap();
        }
        channels::reserve(&mut out, f);
        interfaces::reserve(&mut out, f, &mut addr);
        // A returned view contains a borrowed data pointer and its bounds.
        // Reserve its descriptor in the caller once, even for a call in a loop.
        for inst in &f.code {
            if let Action::Bind(dst, _, Some(_)) = inst.op {
                if matches!(f.locals[dst].ty, Ty::Buffer(_) | Ty::String) {
                    writeln!(out, "  %view{dst} = alloca %buf, align 8").unwrap();
                    addr[dst] = format!("%view{dst}");
                }
            }
        }
        for (id, inst) in f.code.iter().enumerate() {
            let mut ptr = |p| address(f, &addr, p, &mut seq, &mut out);
            let byte = |p: &Place| {
                p.index.is_some()
                    && matches!(f.locals[p.slot].ty, Ty::Buffer(Element::Byte) | Ty::String)
            };
            let line = match &inst.op {
                Action::PushDefer(level,name,args) => defer::push(&mut header,id,*level,name,args),
                Action::DrainDefers(n) if stack => format!("call void @defer.drain(ptr %deferred, i64 {n})"),
                Action::DrainDefers(_) | Action::CheckClose(_) => continue,
                Action::Detached(..) => unreachable!("invalid task reached emission"),
                Action::Launch(name, args) => tasks::launch(name, args),
                Action::AfterFunc(t, delay, name, args) => afterfunc::call(*t, delay, name, args),
                Action::ReserveClose(_) => continue,
                Action::MakeChannel(t, n, kind) => channels::make(&mut header, f, *t, n, *kind),
                Action::Load(t,p) if matches!(f.ty(*p),Ty::OnceFn(_)) => format!(
                    "%t{t} = call ptr @gown.sync.share(ptr {})",ptr(*p)),
                Action::Load(t,p) if f.ty(*p).shared_handle() => format!(
                    "%handle{id} = load ptr, ptr {}, align 8\n  %t{t} = call ptr @chan.retain(ptr %handle{id})", ptr(*p)),
                Action::Length(t,s,capacity) if matches!(f.locals[*s].ty, Ty::Channel(_)) => format!(
                    "%handle{id} = load ptr, ptr {}, align 8\n  %t{t} = call i64 @chan.size(ptr %handle{id}, i1 {capacity})", addr[*s]),
                Action::Send(handle, x, kind) => channels::send(handle, x, *kind),
                Action::CloseChannel(handle) => format!("call void @chan.close(ptr {})", value(handle)),
                Action::Select(t, choices, default) => channels::select(*t, choices, *default),
                Action::Selected(t, ok, i, kind) => channels::selected(*t, *ok, *i, *kind),
                Action::Receive(t, ok, handle, kind) => channels::receive(*t, *ok, handle, *kind),
                Action::StreamBorrow(dst, _, temp) => format!("store {} %t{temp}, ptr %s{dst}, align 8", ty(f.locals[*dst].ty)),
                Action::Interface(dst,source,methods)=> interfaces::bind(*dst,&ptr(*source),methods),
                Action::BadPattern(t, kind) => format!("%t{t} = insertvalue %error zeroinitializer, ptr {}, 0", pattern_error(*kind)),
                Action::NoRows(t) => format!("%t{t} = insertvalue %error zeroinitializer, ptr @.no_rows, 0"),
                Action::ContextError(t, timeout) => {
                    let error = if *timeout { "deadline" } else { "canceled" };
                    format!("%t{t} = insertvalue %error zeroinitializer, ptr @.context.{error}, 0")
                }
                Action::EndOfFile(t) => format!("%t{t} = insertvalue %error zeroinitializer, ptr @.eof, 0"),
                Action::Move(t,s) => {
                    let kind = ty(f.locals[*s].ty);
                    format!("%t{t} = load {kind}, ptr %s{s}, align 8\n  store {kind} zeroinitializer, ptr %s{s}, align 8")
                }
                Action::ByteLiteral(t,bytes) => {
                    let name = data_constant(&mut header, bytes, &mut text_seq);
                    let n = bytes.len();
                    format!("%t{t} = call %buf @buf.make(i64 {n}, i64 {n}, i64 1)\n  %init{id} = extractvalue %buf %t{t}, 0\n  call void @llvm.memcpy.p0.p0.i64(ptr %init{id}, ptr {name}, i64 {n}, i1 false)")
                }
                Action::Vacant(s,k,n)=>format!("%empty{id} = call %buf @owners.make(i64 {n}, i64 {n}, i64 {})\n  store %buf %empty{id}, ptr {}, align 8",owners::stride(*k),addr[*s]),
                Action::NewOwners(t,k,n,c)=>format!("%t{t} = call %buf @owners.make(i64 {}, i64 {}, i64 {})",value(n),value(c),owners::stride(*k)),
                Action::PushOwner(t,k,buf,x)=>owners::push(*t,*k,buf,x),
                Action::TakeOwner(t,p)=>owners::take(*t,*p,f,&addr[p.slot],ptr(*p)),
                Action::CloneOwners(t,s)=>{
                    let Ty::Owners(k,_)=f.locals[*s].ty else{unreachable!()};
                    format!("%t{t} = call %buf @owners.clone.{}(ptr {})",owners::symbol(k),addr[*s])
                }
                Action::Make(t,e,n,c)=>format!("%t{t} = call %buf @buf.make(i64 {}, i64 {}, i64 {})",value(n),value(c),width(*e)),
                Action::Slice(t, slot, (low, _), (high, _)) => {
                    match f.locals[*slot].ty {
                        Ty::String => format!("%t{t} = call %buf @string.slice(ptr {}, i64 {}, i64 {})", addr[*slot], value(low), value(high)),
                        Ty::Buffer(element) => format!("%t{t} = call %buf @buf.slice(ptr {}, i64 {}, i64 {}, i64 {})", addr[*slot], value(low), value(high), width(element)),
                        _ => unreachable!(),
                    }
                }
                Action::Append(t,e,buf,x)=>format!("%t{t} = call %buf @buf.append(%buf {}, i64 {}, i64 {})",value(buf),value(x),width(*e)),
                // Fixed array lengths are static. The MIR read keeps the
                // array loan live without loading any bytes through the pointer.
                Action::Length(t,s,_) if matches!(f.locals[*s].ty, Ty::Array(..)) => {
                    let Ty::Array(n, _) = f.locals[*s].ty else { unreachable!() };
                    format!("%t{t} = add i64 0, {n}")
                }
                Action::Length(t,s,_) if !grouped && f.locals[*s].ty == Ty::COUNTS => format!(
                    "%desc{id} = load %buf, ptr {}, align 8\n  %words{id} = extractvalue %buf %desc{id}, 1\n  %t{t} = lshr i64 %words{id}, 1", addr[*s]),
                Action::Length(t,s,cap)=>format!("%desc{id} = load %buf, ptr {}, align 8\n  %t{t} = extractvalue %buf %desc{id}, {}",addr[*s],if *cap{2}else{1}),
                Action::MapBind(dst,_,t)=>{addr[*dst]=format!("%t{t}");continue;}
                Action::MapIter(t,s,index,key)=>{
                    let Ty::Map(m)=f.locals[*s].ty else{unreachable!()};
                    maps::iter(*t,m,&addr[*s],index,*key)
                }
                Action::MapLookup(t, ok, s, MapKey::Literal(key)) if !grouped => {
                    let next = keys.len();
                    let k = *keys.entry(key.as_str()).or_insert(next);
                    let mut result = format!("%pair{id} = call {{ i64, i64 }} @map.get(ptr {}, i64 {k})\n  %t{t} = extractvalue {{ i64, i64 }} %pair{id}, 0", addr[*s]);
                    if let Some(flag) = ok {
                        write!(result, "\n  %t{flag} = extractvalue {{ i64, i64 }} %pair{id}, 1").unwrap();
                    }
                    result
                }
                Action::MapLookup(_,_,s,_)|Action::MapSet(s,..)|Action::MapTake(_,_,s,_) if grouped=>{
                    let Ty::Map(m)=f.locals[*s].ty else{unreachable!()};
                    maps::access(&inst.op,id,m,&addr[*s],ptr,&mut header,&mut text_seq)
                }
                Action::MapLookup(..)|Action::MapTake(..)=>unreachable!(),
                Action::MapSet(s, key, x) => {
                    let MapKey::Literal(key)=key else{unreachable!()};
                    let next = keys.len();
                    let k = *keys.entry(key.as_str()).or_insert(next);
                    match x {
                        Some(v) => format!("call void @map.set(ptr {}, i64 {k}, i64 {})",addr[*s],value(v)),
                        None => format!("call void @map.delete(ptr {}, i64 {k})",addr[*s]),
                    }
                }
                Action::Release(p) => {
                    let dest = ptr(*p);
                    let kind = ty(f.ty(*p));
                    let cleanup = drop_value(f.ty(*p), &format!("%old{id}"), id);
                    format!("%old{id} = load {kind}, ptr {dest}, align 8\n  store {kind} zeroinitializer, ptr {dest}, align 8\n  {cleanup}")
                }
                Action::Discard(t,kind)=>drop_value(*kind,&format!("%t{t}"),id),
                Action::ReleaseFields(t,kind)=>drop_fields(*kind,&format!("%t{t}"),id),
                Action::Load(t,p) | Action::RangeLoad(t,p) if byte(p)=>format!("%byte{id} = load i8, ptr {}, align 1\n  %t{t} = zext i8 %byte{id} to i64",ptr(*p)),
                Action::Store(p,x) if byte(p)=>format!("call void @buf.byte(ptr {}, i64 {})",ptr(*p),value(x)),
                Action::Bind(dst,_,Some(t)) if matches!(f.locals[*dst].ty,Ty::Buffer(_) | Ty::String) => {
                    format!("store %buf %t{t}, ptr %view{dst}, align 8")
                }
                Action::Embedded(dst,files) => {
                    addr[*dst] = assets.entry(std::rc::Rc::as_ptr(files)).or_insert_with(||
                        embedded(&mut header,&mut text_seq,f.locals[*dst].ty,files)
                    ).clone();
                    continue;
                }
                Action::Bind(dst,src,pointer)=>{
                    addr[*dst]=match pointer{Some(t)=>format!("%t{t}"),None=>ptr(*src)};
                    continue;
                }
                Action::Load(t, s) | Action::RangeLoad(t, s) => format!("%t{t} = load {}, ptr {}, align {}",ty(f.ty(*s)), ptr(*s),alignment(f.ty(*s))),
                Action::Store(s, x) => format!("store {} {}, ptr {}, align {}", ty(f.ty(*s)),value(x), ptr(*s),alignment(f.ty(*s))),
                Action::Zero(s)=>initialize(f.locals[*s].ty, &addr[*s], id),
                Action::CheckByte(v) => format!("%byteok{id} = icmp ult i64 {}, 256\n  call void @buf.check(i1 %byteok{id})", value(v)),
                Action::Bounds(v,n)=>format!("%ok{id} = icmp ult i64 {}, {n}\n  br i1 %ok{id}, label %in{id}, label %trap{id}\ntrap{id}:\n  call void @llvm.trap()\n  unreachable\nin{id}:",value(v)),
                Action::Compute(t,op,x,y,kind)=>compute(*t,*op,x,y,*kind),
                Action::Convert(t,x,from,to)=>convert(*t,x,*from,*to),
                Action::FloatCast(t,x,from,to)=>float::cast(*t,x,*from,*to),
                Action::FloatNeg(t,x,k)=>format!("%t{t} = xor i{} {}, {}",k.bits(),value(x),k.negative(0)),
                Action::ShiftCount(t,x)=>format!("%high.count{t} = icmp ult i64 {v}, 64\n  %t{t} = select i1 %high.count{t}, i64 {v}, i64 64",v=value(x)),
                Action::Invoke(dst, slot, args) => {
                    let mut conversions = String::new();
                    let params = args.iter().enumerate()
                        .map(|(index, arg)| match arg {
                            Argument::Value(value, Ty::Bool, _) => abi.argument(&mut conversions, id, index, value),
                            Argument::Value(v, kind, _) => format!("{} {}", ty(*kind), value(v)),
                            Argument::Borrow(place, ..) => format!("ptr {}", ptr(*place)),
                            Argument::StaticString(text) => format!("ptr {}", static_text(&mut header, text, &mut text_seq)),
                            _ => unreachable!("checked callback argument"),
                        })
                        .collect::<Vec<_>>().join(", ");
                    out.push_str(&conversions);
                    match dst {
                        Some((t, Ty::Bool)) => abi.call(*t, &format!("{}({params})",addr[*slot])),
                        Some((t, kind)) => format!("%t{t} = call {} {}({params})", ty(*kind), addr[*slot]),
                        None => format!("call void {}({params})", addr[*slot]),
                    }
                }
                Action::Call(dst, name, args) if matches!(name.as_str(), "io.MultiReader" | "io.MultiWriter") => {
                    interfaces::bind_streams(id, dst[0].0, args, &mut ptr)
                }
                Action::Call(dst, name, args) => {
                    let foreign = c_names.contains(name.as_str());
                    let slot=interfaces::index(name);
                    let mut conversions = String::new();
                    let params = args
                        .iter()
                        .enumerate()
                        .map(|(index, a)| match a {
                            Argument::Function(name) => {
                                let prefix = if c_names.contains(name.as_str()) { "" } else { "gown." };
                                format!("ptr @{prefix}{name}")
                            }
                            Argument::Forward(slot, _) => format!("ptr {}", addr[*slot]),
                            Argument::Value(x,Ty::Bool,_) if abi.takes_i1(name) => abi.argument(&mut conversions, id, index, x),
                            Argument::Value(x,t,_) => format!("{} {}",ty(*t), value(x)),
                            Argument::Borrow(s, ..) if index==0 && slot.is_some()=>{
                                interfaces::target(&mut conversions,id,&ptr(*s),slot.unwrap());
                                format!("ptr %iface.object{id}")
                            }
                            Argument::Borrow(s, ..) => format!("ptr {}", ptr(*s)),
                            Argument::Text(text) if name=="json.issue"=>issues.literal(&mut header,text,&mut text_seq),
                            Argument::Text(text) => {
                                let name = text_constant(&mut header,text,&mut text_seq);
                                format!("ptr {name}, i64 {}",text.len())
                            }
                            Argument::StaticString(text) => {
                                format!("ptr {}", static_text(&mut header, text, &mut text_seq))
                            }

                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push_str(&conversions);
                    let name=if name=="json.issue"{"errors.New"}else{name};
                    let prefix=if foreign{""}else{"gown."};
                    let target = if name=="sync.onceNew" {
                        let Argument::Function(target)=&args[0] else {unreachable!()};
                        format!("@once.make.{target}({params})")
                    } else if name=="sync.onceRun" {
                        writeln!(out,"  %once{id} = call ptr @once.function({params})").unwrap();
                        format!("%once{id}({params})")
                    } else if slot.is_some(){format!("%iface.method{id}({params})")}else{format!("@{prefix}{name}({params})")};
                    match dst.as_slice() {
                        [] => format!("call void {target}"),
                        &[(t,Ty::Bool)] if abi.returns_i1(name) => abi.call(t, &target),
                        &[(t,res)] => format!("%t{t} = call {} {target}",ty(res)),
                        many => {
                            let types = many.iter().map(|x| x.1).collect::<Vec<_>>();
                            let res = result_type(&types);
                            let mut code = format!("%results{id} = call {res} {target}");
                            for (i,(t,_)) in many.iter().enumerate() {
                                write!(code,"\n  %t{t} = extractvalue {res} %results{id}, {i}").unwrap();
                            }
                            code
                        }
                    }
                }
                Action::PrintError(x) => format!("call void @error.print(%error {})", value(x)),
                Action::Print(x,Ty::Float(k))=>float::print(id,x,*k),
                Action::Print(x,kind) => format!(
                    "call i32 (ptr, ...) @printf(ptr @.{}, i64 {})",
                    if *kind==Integer::Uint64.ty() {"unsigned"} else {"decimal"}, value(x)
                ),
Action::Text(text) => {
                    let name = text_constant(&mut header,text,&mut text_seq);
                    format!("call i32 @puts(ptr {name})")
                }
                Action::StaticText(slot,text) => {
                    addr[*slot] = static_text(&mut header, text, &mut text_seq);
                    continue;
                }
                Action::OwnedText(t,text) => {
                    let name = text_constant(&mut header,text,&mut text_seq);
                    format!("%t{t} = call %buf @string.own(ptr {name}, i64 {})",text.len())
                }
                Action::FileError(t, cause) => {
                    let symbol = match cause {
                        FileError::Invalid => "invalid",
                        FileError::Permission => "permission",
                        FileError::Exist => "exists",
                        FileError::NotExist => "not_found",
                        FileError::Closed => "file_closed",
                    };
                    format!("%t{t} = insertvalue %error zeroinitializer, ptr @.{symbol}, 0")
                },
                Action::PrintString(s) => format!("call void @string.print(ptr {})", ptr(*s)),

                Action::Label(label)=>format!("bb{label}:"),
                Action::Jump(label)=> format!("br label %bb{label}"),
                Action::Branch(v,a,b)=> format!("%cond{id} = icmp ne i64 {}, 0\n  br i1 %cond{id}, label %bb{a}, label %bb{b}",value(v)),
                Action::ReturnView(s)=>format!("%result{id} = load %buf, ptr {}, align 8\n  ret %buf %result{id}",addr[*s]),
                Action::Return(values) if owned_zones && f.name == "main" => format!("call void @tz.release()\n  {}", return_values(id, f, values, &abi)),
                Action::Return(values) => return_values(id, f, values, &abi),
            };
            let line =
                helper_calls.wrap(inst, id, line, |p| address(f, &addr, p, &mut seq, &mut out));
            lines.instruction(&mut out, &line, inst.at);
        }
        out.push_str("}\n");
    }
    if calls("errors.As") {
        issues.emit(&mut header);
    }
    out.push_str(&lines.metadata);
    header + &out
}
