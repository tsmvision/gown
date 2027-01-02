//! Owner collections keep one allocation for the initialized prefix.
//! Always obtain the element stride from the actual LLVM layout.
use super::*;
use crate::OwnedItem;

pub(super) fn stride(k: OwnedItem) -> String {
    format!(
        "ptrtoint (ptr getelementptr ({}, ptr null, i64 1) to i64)",
        ty(k.ty())
    )
}

pub(super) fn symbol(k: OwnedItem) -> String {
    match k {
        OwnedItem::Text => "string".into(),
        OwnedItem::StringSlice => "strings".into(),
        OwnedItem::ByteSlices => "byte.slices".into(),
        OwnedItem::Buffer(Element::Byte) => "bytes".into(),
        OwnedItem::Buffer(Element::Int) => "words".into(),
        OwnedItem::Record(id, _) => format!("record.{id}"),
    }
}

pub(super) fn push(t: Temp, k: OwnedItem, src: &Operand, x: &Operand) -> String {
    let (base, step, item) = (value(src), stride(k), ty(k.ty()));
    format!(
        "%size{t} = extractvalue %buf {base}, 1
  %t{t} = call %buf @owners.extend(%buf {base}, i64 {step})
  %base{t} = extractvalue %buf %t{t}, 0
  %dest{t} = getelementptr {item}, ptr %base{t}, i64 %size{t}
  store {item} {}, ptr %dest{t}, align 8",
        value(x)
    )
}

pub(super) fn take(t: Temp, p: Place, f: &Function, root: &str, slot: String) -> String {
    let Ty::Owners(k,size)=f.locals[p.slot].ty else {unreachable!()};
    let item = ty(k.ty());
    let clear = if size.is_some() {
        format!("store {item} zeroinitializer, ptr {slot}, align 8")
    } else {
        format!(
            "call void @owners.remove(ptr {root}, ptr {slot}, i64 {}, i64 {})",
            value(&p.index.unwrap()),
            stride(k)
        )
    };
    format!("%t{t} = load {item}, ptr {slot}, align 8\n  {clear}")
}

// Each descriptor is replaced exactly once. The temporary shallow
// representation is never published or dropped as an independent owner.
fn descriptors(info: &[RecordInfo], kind: Ty, path: &str, fields: &mut Vec<(String, Ty)>) {
    match kind {
        Ty::String | Ty::Buffer(_) | Ty::Owners(_, None) => fields.push((path.into(), kind)),
        Ty::OwnedRecord(id, _) => {
            for (i, &k) in info[id].descriptors.iter().enumerate() {
                descriptors(info, k, &format!("{path}, 1, {i}"), fields);
            }
            for (i, &k) in info[id].nested.iter().enumerate() {
                descriptors(info, k, &format!("{path}, 3, {i}"), fields);
            }
        }
        Ty::Record(..) => (), // Embedded scalar records copy with the parent.
        _ => unreachable!("only clonable owners are collection elements"),
    }
}
pub(super) fn helpers(out: &mut String, k: OwnedItem, info: &[RecordInfo]) {
    let (name, item, step) = (symbol(k), ty(k.ty()), stride(k));
    let cleanup = drop_value(k.ty(), "%old", 0);
    writeln!(
        out,
        "
define internal void @owners.drop.{name}(%buf %src) {{
entry:
  %len = extractvalue %buf %src, 1
  %base = extractvalue %buf %src, 0
  br label %test
test:
  %n = phi i64 [ %len, %entry ], [ %prev, %release ]
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %done, label %release
release:
  %prev = sub i64 %n, 1
  %p = getelementptr {item}, ptr %base, i64 %prev
  %old = load {item}, ptr %p, align 8
  {cleanup}
  br label %test
done:
  call void @buf.drop(%buf %src)
  ret void
}}
define internal %buf @owners.clone.{name}(ptr %src) {{
entry:
  %input = load %buf, ptr %src, align 8
  %len = extractvalue %buf %input, 1
  %base = extractvalue %buf %input, 0
  %result = call %buf @owners.make(i64 %len, i64 %len, i64 {step})
  %data = extractvalue %buf %result, 0
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %copy ]
  %end = icmp eq i64 %i, %len
  br i1 %end, label %done, label %copy
copy:
  %p = getelementptr {item}, ptr %base, i64 %i
  %dst = getelementptr {item}, ptr %data, i64 %i
  %source = load {item}, ptr %p, align 8"
    )
    .unwrap();
    let mut fields = vec![];
    descriptors(info, k.ty(), "", &mut fields);
    let mut prev = "%source".to_owned();
    for (i, (path, kind)) in fields.iter().enumerate() {
        let w = match kind {
            Ty::String => 1,
            Ty::Buffer(e) => width(*e),
            Ty::Owners(k, None) if path.is_empty() => {
                writeln!(
                    out,
                    "  %copy{i} = call %buf @owners.clone.{}(ptr %p)",
                    symbol(*k)
                )
                .unwrap();
                prev = format!("%copy{i}");
                continue;
            }
            Ty::Owners(k, None) => {
                // Clone nested slices from their original address. The
                // shallow descriptor must never become a second owner.
                let indices = path.replace(", ", ", i32 ");
                writeln!(
                    out,
                    "  %field.ptr{i} = getelementptr {item}, ptr %p, i32 0{indices}
  %inner{i} = call %buf @owners.clone.{}(ptr %field.ptr{i})
  %copy{i} = insertvalue {item} {prev}, %buf %inner{i}{path}",
                    symbol(*k)
                )
                .unwrap();
                prev = format!("%copy{i}");
                continue;
            }
            _ => unreachable!(),
        };
        if path.is_empty() {
            writeln!(
                out,
                "  %copy{i} = call %buf @owners.copy(%buf %source, i64 {w})"
            )
            .unwrap();
        } else {
            writeln!(
                out,
                "  %descriptor{i} = extractvalue {item} %source{path}
  %d{i} = call %buf @owners.copy(%buf %descriptor{i}, i64 {w})
  %copy{i} = insertvalue {item} {prev}, %buf %d{i}{path}"
            )
            .unwrap();
        }
        prev = format!("%copy{i}");
    }
    writeln!(
        out,
        "  store {item} {prev}, ptr %dst, align 8
  %next = add i64 %i, 1
  br label %test
done:
  ret %buf %result
}}"
    )
    .unwrap();
}
