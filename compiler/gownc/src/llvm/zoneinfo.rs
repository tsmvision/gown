//! Read-only access to the stored ZIP members in Go's timezone archive.
use super::*;

const ARCHIVE: &[u8] = include_bytes!("../../../../src/time/tzdata/zoneinfo.zip");

// Keep the archive out of programs that do not load or inspect zone rules.
// Package helpers are lowered as a unit even when their public operations are unused.
fn requested(functions: &[Function]) -> bool {
    let needs_archive = |name: &str| matches!(name, "time.LoadLocation" | "time.Time.ZoneBounds");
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

pub(super) fn emit(header: &mut String, functions: &[Function], seq: &mut usize) {
    let data = if requested(functions) { ARCHIVE } else { &[] };
    let address = data_constant(header, data, seq);
    let size = data.len();
    writeln!(
        header,
        "define internal i64 @gown.time.tzLength() {{
  ret i64 {size}
}}

define internal i64 @gown.time.tzByte(i64 %i) {{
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
