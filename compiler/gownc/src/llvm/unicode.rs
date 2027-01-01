//! Emit the same inclusive ranges that define identifier characters.
use crate::unicode::TABLES;
use std::fmt::Write;

pub(super) fn categories(ir: &mut String) {
    let count: usize = TABLES.iter().map(|(_, rows)| rows.len()).sum();
    write!(
        ir,
        "\n@.unicode.categories = private constant [{count} x [3 x i32]] ["
    )
    .unwrap();
    let mut sep = "\n";
    for &(_, rows) in TABLES {
        for &(lo, hi, stride) in rows {
            write!(ir, "{sep}  [3 x i32] [i32 {lo}, i32 {hi}, i32 {stride}]").unwrap();
            sep = ",\n";
        }
    }
    writeln!(
        ir,
        r#"
]

define internal i64 @gown.internal.rangeField(i64 %row, i64 %column) {{
entry:
  %inside = icmp ult i64 %row, {count}
  %valid = icmp ult i64 %column, 3
  %ok = and i1 %inside, %valid
  br i1 %ok, label %read, label %invalid
read:
  %cell = getelementptr [{count} x [3 x i32]], ptr @.unicode.categories, i64 0, i64 %row, i64 %column
  %item = load i32, ptr %cell, align 4
  %value = zext i32 %item to i64
  ret i64 %value
invalid:
  call void @llvm.trap()
  unreachable
}}"#
    )
    .unwrap();
}
