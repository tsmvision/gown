//! Typed slots share the same group traversal and key representation.
//! Only the value type affects layout, the miss value and finalization.
use super::*;
use crate::maps::{Entry, Key, Map};

pub(super) fn grouped(fs: &[Function]) -> bool {
    fs.iter().any(|f| {
        f.ret
            .iter()
            .chain(f.locals.iter().map(|l| &l.ty))
            .any(|&t| matches!(t, Ty::Map(_)) && t != Ty::COUNTS)
            || f.code.iter().any(|inst| match &inst.op {
                Action::MapLookup(_, _, _, key) | Action::MapSet(_, key, _) => {
                    !matches!(key, MapKey::Literal(_))
                }
                Action::MapTake(..) | Action::MapIter(..) => true,
                Action::Call(_, name, _) if name == "maps.DeleteFunc" => true,
                Action::Discard(_, t @ Ty::Map(_)) => *t != Ty::COUNTS,
                _ => false,
            })
    })
}

pub(super) fn symbol(m: Map) -> String {
    match m.item {
        Entry::Owner(k) => owners::symbol(k),
        Entry::Collection(k) => format!("slice.{}", owners::symbol(k)),
        _ => ty(m.item.ty()),
    }
}

fn stride(m: Map) -> String {
    // Include target padding, even for byte and bool values.
    format!(
        "ptrtoint (ptr getelementptr ({{ %buf, {} }}, ptr null, i64 1) to i64)",
        ty(m.item.ty())
    )
}

pub(super) fn sync_library() -> String {
    include_str!("sync_map.ll").replace("COUNT_STRIDE", &stride(Map::COUNTS))
}

pub(super) fn library(result: &str) -> String {
    let mut source = String::from(include_str!("map_api.ll"));
    for (suffix, key) in [("", "ptr %cell"), ("Int", "i64 %word")] {
        source.push_str(
            &include_str!("map-delete.ll")
                .replace("KEY_SUFFIX", suffix)
                .replace("KEY_VALUE", key),
        );
    }
    source
        .replace("COUNT_STRIDE", &stride(Map::COUNTS))
        .replace("PREDICATE_RESULT", result)
}

fn release(m: Map, dest: &str, id: usize) -> String {
    let item = m.item.ty();
    if !item.needs_release() {
        return String::new();
    }
    let old = format!("%prior.item{id}");
    format!(
        "{old} = load {}, ptr {dest}, align 8\n  {}\n  ",
        ty(item),
        drop_value(item, &old, id)
    )
}

pub(super) fn helpers(out: &mut String, m: Map) {
    let (name, step, item, cleanup) = (
        symbol(m),
        stride(m),
        ty(m.item.ty()),
        release(m, "%value", 0),
    );
    writeln!(
        out,
        "@map.zero.{name} = private constant {item} zeroinitializer, align 8
define internal void @map.drop.{name}(%buf %owner) {{
entry:
  %n = extractvalue %buf %owner, 1
  %base = extractvalue %buf %owner, 0
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %drop ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %finish, label %drop
drop:
  %cell = call ptr @map.cell(ptr %base, i64 %i, i64 {step})
  %key = load %buf, ptr %cell, align 8
  %value = getelementptr %buf, ptr %cell, i64 1
  {cleanup}call void @map.release(%buf %key)
  %next = add i64 %i, 1
  br label %test
finish:
  call void @buf.drop(%buf %owner)
  ret void
}}"
    )
    .unwrap();
}

fn scalar(out: &mut String, id: usize, k: Key, x: &Operand) -> String {
    let kind = ty(k.ty());
    let mut bits = value(x);
    let mut tag = "-2".to_owned();
    if let Key::Real(f) = k {
        // Both zeros are the same key. NaNs are distinct on every insert.
        let (mask, inf) = if f.bits() == 32 {
            (0x7fff_ffff, 0x7f80_0000)
        } else {
            (i64::MAX, 0x7ff0_0000_0000_0000_i64)
        };
        write!(
            out,
            "%abs.key{id} = and {kind} {bits}, {mask}
  %zero.key{id} = icmp eq {kind} %abs.key{id}, 0
  %nan.key{id} = icmp ugt {kind} %abs.key{id}, {inf}
  %canonical{id} = select i1 %zero.key{id}, {kind} 0, {kind} {bits}
  %tag.key{id} = select i1 %nan.key{id}, i64 -3, i64 -2\n  "
        )
        .unwrap();
        bits = format!("%canonical{id}");
        tag = format!("%tag.key{id}");
    }
    if kind != "i64" {
        write!(out, "%wide.key{id} = zext {kind} {bits} to i64\n  ").unwrap();
        bits = format!("%wide.key{id}");
    }
    write!(out,"%hash.key{id} = insertvalue %buf zeroinitializer, i64 {bits}, 1\n  %key{id} = insertvalue %buf %hash.key{id}, i64 {tag}, 2\n  ").unwrap();
    format!("%key{id}")
}

pub(super) fn access(
    op: &Action,
    id: usize,
    m: Map,
    owner: &str,
    mut address: impl FnMut(Place) -> String,
    header: &mut String,
    seq: &mut usize,
) -> String {
    let mut out = String::new();
    let key = match op {
        Action::MapLookup(_, _, _, k) | Action::MapSet(_, k, _) | Action::MapTake(_, _, _, k) => k,
        _ => unreachable!(),
    };
    let k = match key {
        MapKey::Read(p) => {
            write!(
                out,
                "%key{id} = load %buf, ptr {}, align 8\n  ",
                address(*p)
            )
            .unwrap();
            format!("%key{id}")
        }
        MapKey::Transfer(x) => value(x),
        MapKey::Scalar(x) => scalar(&mut out, id, m.key, x),
        MapKey::Literal(s) => {
            let p = text_constant(header, s, seq);
            format!("{{ ptr {p}, i64 {}, i64 -1 }}", s.len())
        }
    };
    let (item, step, name) = (ty(m.item.ty()), stride(m), symbol(m));
    let dest = format!("%entry{id}");
    if let Action::MapSet(_, _, Some(v)) = op {
        let cleanup = release(m, &dest, id);
        write!(out,"{dest} = call ptr @map.put(ptr {owner}, %buf {k}, i64 {step})\n  {cleanup}store {item} {}, ptr {dest}, align 8",value(v)).unwrap();
        return out;
    }
    write!(out,"%index{id} = call i64 @map.find(ptr {owner}, %buf {k}, i64 {step})\n  {dest} = call ptr @map.value(ptr {owner}, i64 %index{id}, i64 {step}, ptr @map.zero.{name})").unwrap();
    let take = matches!(op, Action::MapTake(..));
    if let Action::MapLookup(t, _, _, _) | Action::MapTake(t, ..) = op {
        if !take && m.item.ty().needs_release() {
            write!(out, "\n  %t{t} = getelementptr i8, ptr {dest}, i64 0").unwrap();
        } else {
            write!(out, "\n  %t{t} = load {item}, ptr {dest}, align 8").unwrap();
        }
        if let Action::MapLookup(_, Some(ok), _, _) | Action::MapTake(_, ok, ..) = op {
            write!(
                out,
                "\n  %found{id} = icmp ne i64 %index{id}, -1\n  %t{ok} = zext i1 %found{id} to i64"
            )
            .unwrap();
        }
    }
    if !matches!(op, Action::MapLookup(..)) {
        let cleanup = if take {
            String::new()
        } else {
            release(m, &dest, id)
        };
        write!(
            out,
            "\n  {cleanup}call void @map.erase(ptr {owner}, i64 %index{id}, i64 {step})"
        )
        .unwrap();
    }
    out
}

pub(super) fn iter(t: Temp, m: Map, owner: &str, index: &Operand, key: bool) -> String {
    let mut out=format!("%base.map{t} = load ptr, ptr {owner}, align 8\n  %slot.map{t} = call ptr @map.cell(ptr %base.map{t}, i64 {}, i64 {})\n  ",value(index),stride(m));
    if key && m.key != Key::Text {
        let kind = ty(m.key.ty());
        write!(
            out,
            "%scalar.map{t} = getelementptr %buf, ptr %slot.map{t}, i32 0, i32 1\n  "
        )
        .unwrap();
        if kind == "i64" {
            write!(out, "%t{t} = load i64, ptr %scalar.map{t}, align 8").unwrap();
        } else {
            write!(out,"%bits.map{t} = load i64, ptr %scalar.map{t}, align 8\n  %t{t} = trunc i64 %bits.map{t} to {kind}").unwrap();
        }
    } else if key || m.item.ty().needs_release() {
        write!(
            out,
            "%t{t} = getelementptr %buf, ptr %slot.map{t}, i64 {}",
            usize::from(!key)
        )
        .unwrap();
    } else {
        write!(out,"%value.map{t} = getelementptr %buf, ptr %slot.map{t}, i64 1\n  %t{t} = load {}, ptr %value.map{t}, align 8",ty(m.item.ty())).unwrap();
    }
    out
}
