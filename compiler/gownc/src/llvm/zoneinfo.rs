//! Read-only access to the stored ZIP members in Go's timezone archive.
use super::*;

const ARCHIVE: &[u8] = include_bytes!("../../../../src/time/tzdata/zoneinfo.zip");

// Keep the archive out of programs that use clocks or fixed offsets only.
// Package helpers are lowered as a unit even when their public loader is unused.
fn requested(functions: &[Function]) -> bool {
    const LOAD: &str = "time.LoadLocation";
    functions.iter().flat_map(|f| &f.code).any(|i| match &i.op {
        Action::Call(_, name, args) | Action::Detached(name, args) => {
            name == LOAD
                || args
                    .iter()
                    .any(|a| matches!(a, Argument::Function(n) if n == LOAD))
        }
        Action::Launch(name, _) | Action::PushDefer(_, name, _) => name == LOAD,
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
