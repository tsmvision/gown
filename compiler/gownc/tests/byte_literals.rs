use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        r#"package main
import b "bytes"
func edit(data &mut []byte) {{ data[0] = 81 }}
func read(flag bool, i int) {{
    data := []byte{{32, 97, 32}}
    {body}
}}
func main() {{}}"#
    )
}

fn reject(body: &str, code: &str) {
    let src = program(body);
    let d = check(&src).expect_err(body);
    assert_eq!(d.code, code, "{body}: {d}");
    assert_eq!(emit_llvm(&src).unwrap_err(), d);
}

#[test]
fn trim_lengths_and_capacities_remain_known_across_owned_and_shared_transfers() {
    for body in [
        "v := b.TrimSpace(data); println(v[1])",
        "v := b.TrimSpace(data); println(data[cap(v)+1])",
        "m := data; v := b.TrimSpace(m); println(v[1])",
        "v := b.TrimSpace(data[1:]); println(v[1])",
        "v := b.TrimSpace(data[:1]); println(v[0])",
        "v := b.TrimSpace(b.TrimSpace(data)); println(v[1])",
        "c := b.Clone(data); data[0] = 10; v := b.TrimSpace(c); println(v[1])",
        "v := b.TrimSpace(data); c := b.Clone(v); println(c[1])",
        "x := []byte{32,194,160,0,255,226,128,128}; v := b.TrimSpace(x); println(v[2])",
        "x := []byte{226,128,128,32}; v := b.TrimSpace(x); println(v[0])",
        "x := []byte{255,226,128,128,128}; v := b.TrimSpace(x); println(v[5])",
        "var x []byte; v := b.TrimSpace(x); println(v[0])",
    ] {
        reject(body, "E104");
    }
    let d = check(include_str!("../../../tests/fail/trim-bytes-end.gown")).unwrap_err();
    assert_eq!((d.code, d.span.line, d.span.column), ("E104", 8, 10));
    assert!(d.message.contains("length 1"));
}

#[test]
fn writes_forget_old_bytes_in_all_ancestors_but_keep_unchanged_dimensions() {
    for change in [
        "data[0] = 81",
        "data[i] = 81",
        "edit(&mut data)",
        "edit(&mut data[:1])",
        "p := &mut data[:2]; q := &mut p[0:1]; q[0] = 81",
        "p := &mut data[0:2]; edit(&mut p[:1])",
        "copy(&mut data, \"xyz\")",
        "copy(&mut data[:2], \"xy\")",
        "if flag { data[0] = 81 }",
        "if flag { data = []byte{1,2,3} }",
        "for i > 0 { data[0] = 81; i-- }",
    ] {
        let src = program(&format!("{change}; v := b.TrimSpace(data); println(v[1])"));
        emit_llvm(&src).unwrap_or_else(|d| panic!("{change}: {d}"));
    }
    for body in [
        "edit(&mut data[1:]); println(data[3])",
        "data[i] = 1; println(data[3])",
        "if flag { data = []byte{1,2,3} }; println(data[3])",
    ] {
        reject(body, "E104");
    }
    emit_llvm(include_str!("../../../tests/pass/trim-bytes-update.gown")).unwrap();
}

#[test]
fn constant_byte_storage_is_private_and_mixed_items_still_use_checked_stores() {
    let ir =
        emit_llvm("package main\nfunc main() { a := []byte{0,128,255}; a[0] = 42; println(a[0]) }")
            .unwrap();
    let main = ir.split_once("define i32 @main()").unwrap().1;
    assert!(ir.contains(r#"c"\00\80\FF\00""#));
    assert_eq!(main.matches("call %buf @buf.make").count(), 1);
    assert_eq!(main.matches("call void @llvm.memcpy").count(), 1);
    assert_eq!(main.matches("call void @buf.byte").count(), 1);
    let mixed = emit_llvm(
        "package main\nfunc read(n int) []byte { return []byte{0,n,255} }\nfunc main() {}",
    )
    .unwrap();
    let read = mixed
        .split_once("define internal %buf @gown.read(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    assert_eq!(read.matches("call void @buf.byte").count(), 3);
    reject("x := []byte{0,256,1}", "E105");
    reject("x := []byte{0,-1,1}", "E105");
    reject("x := []byte{0,true,1}", "E102");
}

#[test]
fn non_text_buffers_never_require_unicode_boundaries() {
    for body in [
        "x := []byte{206,187}; println(len(x[1:]))",
        "x := []byte{226,128,128}; v := b.TrimSpace(x[1:]); println(v[1])",
        "x := []byte{255,226,128,128,128}; v := b.TrimSpace(x); println(v[4])",
        "x := []byte{32,0,32}; v := b.TrimSpace(x); println(v[0])",
        "v := b.TrimSpace(data); println(data[cap(v)])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}
