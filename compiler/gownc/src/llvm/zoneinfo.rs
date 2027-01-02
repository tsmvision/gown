//! Read-only access to the stored ZIP members in Go's timezone archive.
use super::*;

const ARCHIVE: &[u8] = include_bytes!("../../../../src/time/tzdata/zoneinfo.zip");

// Keep the archive out of programs that do not load or inspect zone rules.
// Package helpers are lowered as a unit even when their public operations are unused.
fn requested(functions: &[Function], selected: &[&str]) -> bool {
    let needs_archive = |name: &str| selected.contains(&name);
    functions.iter().flat_map(|f| &f.code).any(|i| match &i.op {
        Action::Call(_, name, args) | Action::Detached(name, args) => {
            needs_archive(name)
                || args
                    .iter()
                    .any(|a| matches!(a, Argument::Function(n) if needs_archive(n)))
        }
        Action::Launch(name, _) | Action::PushDefer(_, name, _) => needs_archive(name),
        _ => false,
    })
}

pub(super) fn uses_owned_data(functions: &[Function]) -> bool {
    requested(functions, &["time.LoadLocationFromTZData"])
}

pub(super) fn emit(
    header: &mut String,
    program: &Program,
    seq: &mut usize,
    owned: bool,
    lookup: bool,
) {
    let functions = &program.functions;
    let data = if program.embed_tzdata
        || requested(functions, &["time.LoadLocation", "time.Time.ZoneBounds"])
    {
        ARCHIVE
    } else {
        &[]
    };
    let address = data_constant(header, data, seq);
    // Adapt go1.27.5 src/time/tzdata/tzdata.go registration at link time.
    // Retain one copy even when no code calls LoadLocation. A data-only
    // import needs neither the time runtime nor allocator declarations.
    if program.embed_tzdata {
        writeln!(
            header,
            "@llvm.used = appending global [1 x ptr] [ptr {address}], section \"llvm.metadata\""
        )
        .unwrap();
    }
    if !lookup {
        return;
    }
    let size = data.len();
    let read_owned = if owned {
        header.push_str(include_str!("zonefile.ll"));
        if !functions.iter().any(|f| f.name == "main") {
            header.push_str("@llvm.global_dtors = appending global [1 x { i32, ptr, ptr }] [{ i32, ptr, ptr } { i32 65535, ptr @tz.release, ptr null }]\n");
        }
        "  %custom = icmp uge i64 %i, 4294967296
  br i1 %custom, label %dynamic, label %archive
dynamic:
  %dynamicByte = call i64 @tz.read(i64 %i)
  ret i64 %dynamicByte
archive:"
    } else {
        // No caller can supply or resolve a dynamic key in this module.
        header.push_str("define internal i64 @gown.time.keepZone(%buf %owner, i64 %bucket) {\n  call void @buf.drop(%buf %owner)\n  ret i64 0\n}\n");
        ""
    };
    writeln!(
        header,
        "define internal i64 @gown.time.tzLength() {{
  ret i64 {size}
}}

define internal i64 @gown.time.tzByte(i64 %i) {{
{read_owned}
  %valid = icmp ult i64 %i, {size}
  call void @buf.check(i1 %valid)
  %p = getelementptr i8, ptr {address}, i64 %i
  %b = load i8, ptr %p, align 1
  %v = zext i8 %b to i64
  ret i64 %v
}}"
    )
    .unwrap();
}
