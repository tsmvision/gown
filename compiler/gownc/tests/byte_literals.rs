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

#[test]
fn reads_use_the_unsigned_byte_at_the_current_view_offset() {
    for (body, code) in [
        ("println(data[data[1]])", "E104"),
        (
            "x := []byte{0,255}; var a [255]int; println(a[x[1]])",
            "E104",
        ),
        ("x := []byte{0,255}; println(42/x[0])", "E107"),
        ("x := []byte{0,255}; println(42%x[0])", "E107"),
        ("x := []byte{255}; x[0]++", "E105"),
        ("v := data[1:]; data[0] = v[0]+159", "E105"),
        ("v := b.TrimSpace(data); println(1/(v[0]-97))", "E107"),
        ("v := b.Clone(data[1:]); d := []byte{v[0]+159}", "E105"),
        ("s := \"λ\"; println(1/(s[1]-187))", "E107"),
        (
            "s := \"xλ猫\"; p := s[1:]; q := p[2:]; println(data[q[0]])",
            "E104",
        ),
        ("s := \"xλ\"; println(data[s[1]])", "E104"),
        (
            "saved := data[0]; edit(&mut data); var dst [32]int; println(dst[saved])",
            "E104",
        ),
        (
            "x := []byte{97,1}; saved := x[1]; v := x[saved:]; println(x[v[0]+1])",
            "E104",
        ),
    ] {
        reject(body, code);
    }
    for body in [
        "s := \"λ\"; var a [207]int; println(a[s[0]])",
        "v := data[1:]; data[0] = v[0]+158",
        "x := []byte{255}; var a [256]int; println(a[x[0]])",
        "x := []byte{0,255}; println(42/x[1])",
        "v := b.TrimSpace(data); println(1/(v[0]-32))",
        "s := \"xλ猫\"; p := s[1:]; q := p[2:]; println(1/(q[0]-206))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn unknown_or_replaced_bytes_keep_the_runtime_checks() {
    for change in [
        "data[0] = i",
        "edit(&mut data[:2])",
        "p := &mut data[:2]; p[0] = i",
        "src:=[]byte{2}; copy(&mut data[:1], src)",
        "if flag { data = []byte{0,0,0} }",
        "if flag { data[0] = 0 }",
        "for i > 0 { data[0] = 0; i-- }",
        "data = []byte{i, 1, 2}",
    ] {
        let src = program(&format!("{change}; println(data[data[0]])"));
        let ir = emit_llvm(&src).unwrap_or_else(|d| panic!("{change}: {d}"));
        assert!(ir.contains("call ptr @buf.at"));
    }
    emit_llvm(include_str!("../../../tests/pass/byte-values.gown")).unwrap();
}

#[test]
fn zero_fill_survives_subranges_and_independent_copies_at_any_size() {
    for body in [
        "x := make([]byte,4); println(1/x[3])",
        "x := make([]byte,4); println(1/x[i])",
        "x := make([]byte,i); println(1/x[0])",
        "x := make([]byte,1152921504606846975); println(1/x[1152921504606846974])",
        "x := make([]byte,4,8); v := x[i:]; println(1/v[0])",
        "x := make([]byte,4); v := x[i:i+2]; w := v[1:]; println(1/w[0])",
        "x := make([]byte,i); c := b.Clone(x); edit(&mut x); println(1/c[0])",
        "x := make([]byte,i); y := x; v := b.TrimSpace(y); println(1/v[0])",
        "x := make([]byte,8); v := b.TrimSpace(x[i:6]); println(1/v[1])",
        "x := make([]byte,4); saved := x[2]; x[2]=9; println(1/saved)",
        "x := make([]byte,2); if flag { x = make([]byte,3) }; println(1/x[0])",
    ] {
        reject(body, "E107");
    }
    reject("x := make([]byte,1); x[0] = x[0]-1", "E105");
    reject("x := make([]byte,3); println(data[x[0]-1])", "E104");
    reject("x := make([]byte,2); println(1/x[2])", "E104");
    reject(
        "x := make([]byte,i); y := b.TrimSpace(x); println(y[len(x)])",
        "E104",
    );
    let ir = emit_llvm(&program(
        "x := make([]byte,1152921504606846975); println(x[0])",
    ))
    .unwrap();
    assert!(ir.len() < 1_000_000);
}

#[test]
fn byte_updates_preserve_independent_owners_and_allow_unknown_values() {
    for update in [
        "x[0]=81",
        "x[i]=81",
        "if flag { x[0]=81 }",
        "edit(&mut x)",
        "edit(&mut x[:1])",
        "p := &mut x[:1]; p[0]=81",
        "copy(&mut x, \"λ\")",
        "x = []byte{81,2,3}",
        "for i > 0 { x[0]=81; i-- }",
    ] {
        let src = program(&format!("x := make([]byte,3); {update}; println(1/x[0])"));
        emit_llvm(&src).unwrap_or_else(|d| panic!("{update}: {d}"));
    }
    reject(
        "x := make([]byte,3); c := b.Clone(x); c[0] = 1; println(1/x[0])",
        "E107",
    );
    emit_llvm(&program(
        "x := make([]byte,3); x=append(x,3); println(1/x[3])",
    ))
    .unwrap();
}

#[test]
fn sparse_byte_edits_track_each_view_and_mask_unknown_values() {
    let bad = include_str!("../../../tests/fail/byte-neighbor.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 8));
    emit_llvm(&bad.replace("data[2]", "data[3]")).unwrap();
    for body in [
        "x := make([]byte,4); x[2]=255; println(1/x[1])",
        "x := make([]byte,4); x[2]=255; println(1/(x[2]-255))",
        "x := make([]byte,4); x[2]=i; println(1/x[3])",
        "x := make([]byte,4); if flag { x[2]=9 }; println(1/x[1])",
        "x := make([]byte,4); if flag { x[2]=9 } else { x[2]=9 }; println(1/(x[2]-9))",
        "x := make([]byte,4); v := &mut x[1:]; w := &mut v[1:]; w[1]=9; println(1/(v[2]-9))",
        "x := make([]byte,4); v := &mut x[1:]; w := &mut v[1:]; w[1]=9; println(1/(x[3]-9))",
        "x := make([]byte,4); x[1]=18; y := b.Clone(x[1:]); x[1]=9; println(1/(y[0]-18))",
        "x := make([]byte,4); x[1]=18; y := b.Clone(x[1:]); y[0]=0; println(1/(x[1]-18))",
        "x := make([]byte,1152921504606846975); x[1152921504606846974]=i; println(1/x[0])",
    ] {
        reject(body, "E107");
    }
    for body in [
        "x := make([]byte,4); x[i]=77; println(1/x[0])",
        "x := make([]byte,4); x[1]=i; println(1/x[1])",
        "x := make([]byte,4); x[1]=255; x[1]=i; println(1/(x[1]-255))",
        "x := make([]byte,4); v := &mut x[i:]; v[0]=255; println(1/x[1])",
        "x := make([]byte,4); x[1]=255; edit(&mut x); println(1/x[0])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
    reject(
        "x := make([]byte,2); x[0]=255; x[1]=x[0]+1; println(1/x[0])",
        "E105",
    );
    reject("x := make([]byte,2); x[0]=255; println(x[x[0]])", "E104");
}

#[test]
fn appending_bytes_updates_the_snapshot_before_later_reads() {
    let bad = include_str!("../../../tests/fail/byte-append.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 9));
    emit_llvm(&bad.replace("]), 0)", "]), 1)")).unwrap();
    for body in [
        "x := make([]byte,4,8); x=append(x,255); println(1/x[3])",
        "x := make([]byte,4); x[2]=27; x=append(x,i); println(1/(x[2]-27))",
        "x := make([]byte,2); x[1]=7; x=append(x,x[1],x[0]); println(1/(x[2]-7))",
        "x := make([]byte,2); x[1]=7; x=append(x,x[1],x[0]); println(1/x[3])",
        "x := make([]byte,3); x[1]=27; y:=append(b.Clone(x[1:2]),73); println(1/(y[0]-27))",
        "x := make([]byte,3); x[1]=27; y:=append(b.Clone(x[1:2]),73); println(1/(y[1]-73))",
        "x := make([]byte,i); x=append(x,0); println(1/x[0])",
        "var x []byte; x=append(x,0,0); println(1/x[i])",
        "x := make([]byte,1152921504606846974,1152921504606846975); x=append(x,31); println(1/(x[1152921504606846974]-31))",
    ] {
        reject(body, "E107");
    }
    reject(
        "x := make([]byte,1); x=append(x,255); x=append(x,x[1]+1)",
        "E105",
    );
    reject(
        "x := make([]byte,1); x=append(x,255); println(x[x[1]])",
        "E104",
    );
    for body in [
        "x:=make([]byte,3); x[2]=7; y:=append(b.Clone(x[:2]),i); println(1/(y[2]-7))",
        "x:=make([]byte,3); x[2]=7; y:=append(b.Clone(x[:2]),1); println(1/(y[2]-7))",
        "x:=make([]byte,i); x=append(x,17); println(1/x[0])",
        "x:=make([]byte,1); if flag { x=append(x,1) } else { x=append(x,0) }; println(1/x[1])",
        "x:=make([]byte,1); for i>0 { x=append(x,1); i-- }; println(1/x[len(x)-1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn known_literal_edits_reach_reads_searches_and_trimmed_views() {
    let bad = include_str!("../../../tests/fail/byte-edit-search.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 11));
    emit_llvm(&bad.replace("at - 2", "at - 1")).unwrap();
    for body in [
        "data[0]=255; println(1/(data[1]-97))",
        "data[0]=255; println(1/(b.LastIndexByte(data,255)-0))",
        "data[1]=255; println(1/(b.IndexByte(data,97)+1))",
        "data[1]=0; v:=b.TrimSpace(data); println(1/v[0])",
        "v := &mut data[1:]; w:=&mut v[:1]; w[0]=255; println(1/b.IndexByte(v,255))",
        "x := b.Clone(data[1:]); x[0]=255; println(1/(data[1]-97))",
        "x := b.Clone(data[1:]); data[1]=0; println(1/(x[0]-97))",
        "x := b.Clone(data[1:]); x[0]=255; println(1/b.IndexByte(x,255))",
        "p := []byte{255}; data[1]=255; println(1/(b.Count(data,p)-1))",
        "x:=[]byte{194,160,0}; x[0]=255; v:=b.TrimSpace(x); println(1/(len(v)-3))",
        "x:=[]byte{255,160,0}; x[0]=194; v:=b.TrimSpace(x); println(1/(len(v)-1))",
    ] {
        reject(body, "E107");
    }
    reject("data[1]=32; v:=b.TrimSpace(data); println(v[0])", "E104");
    for body in [
        "data[1]=i; println(1/(b.IndexByte(data,97)-1))",
        "data[i]=0; println(1/(b.IndexByte(data,97)-1))",
        "data[1]=0; println(1/(b.IndexByte(data,97)-1))",
        "if flag { data[1]=0 }; println(1/(b.IndexByte(data,97)-1))",
        "data[1]=0; edit(&mut data); println(1/(b.IndexByte(data,0)-1))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn literal_append_detaches_the_hidden_suffix_and_refreshes_searches() {
    let bad = include_str!("../../../tests/fail/byte-append-search.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 9));
    emit_llvm(&bad.replace("pos - 1", "pos - 2")).unwrap();
    for body in [
        "x := []byte{7,255}; x=append(x,0); println(1/(b.IndexByte(x,0)-2))",
        "x := []byte{7,255}; x=append(x,0); println(1/(x[1]-255))",
        "x := append(b.Clone(data[1:2]),255,0); println(1/(b.IndexByte(x,32)+1))",
        "x := append(b.Clone(data[1:2]),255,0); println(1/(b.IndexByte(data[2:],32)))",
        "x := append(b.Clone(data[1:1]),0,255); println(1/(b.LastIndexByte(x,255)-1))",
        "x := []byte{9,194}; x=append(x,160); y:=b.TrimSpace(x); println(1/len(y))",
        "x := []byte{7,194}; x=append(x,255); y:=b.TrimSpace(x); println(1/(len(y)-3))",
        "x := []byte{7,255}; old := b.LastIndexByte(x,255); x=append(x,255); println(1/(b.LastIndexByte(x,255)-old-1))",
    ] {
        reject(body, "E107");
    }
    let range = include_str!("../../../tests/fail/byte-append-range.gown");
    let d = check(range).unwrap_err();
    assert_eq!(d, emit_llvm(range).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E105", 6));
    emit_llvm(&range.replace("data[0] + 1", "data[0]")).unwrap();
    for body in [
        "x:=append(b.Clone(data[1:2]),i); println(1/(b.IndexByte(x,32)-1))",
        "x:=append(b.Clone(data[1:2]),255); println(1/(b.IndexByte(x,32)-1))",
        "x:=[]byte{255}; x=append(x,i); println(1/(b.LastIndexByte(x,255)-0))",
        "x:=[]byte{7,194}; x=append(x,160); y:=b.TrimSpace(x); println(1/len(y))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn partial_literal_copies_update_the_window_and_its_ancestors() {
    reject(
        r#"copy(&mut data[:1], "x"); println(data[data[0]])"#,
        "E104",
    );
    let bad = include_str!("../../../tests/fail/byte-copy-search.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 10));
    emit_llvm(&bad.replace("i - 2", "i - 1")).unwrap();
    for body in [
        r#"copy(&mut data, "Z"); println(1/(data[1]-97))"#,
        r#"copy(&mut data[1:], "Z"); println(1/(data[1]-90))"#,
        r#"copy(&mut data[1:], "Z"); println(1/(data[2]-32))"#,
        r#"copy(&mut data[:1], "λ"); println(1/(data[0]-206))"#,
        r#"copy(&mut data[1:2], " "); v:=b.TrimSpace(data); println(1/len(v))"#,
        r#"v:=&mut data[1:]; w:=&mut v[1:]; copy(w, "λ"); println(1/(b.IndexByte(v,206)-1))"#,
        r#"v:=&mut data[1:]; w:=&mut v[1:]; copy(w, "λ"); println(1/(b.IndexByte(data,206)-2))"#,
        r#"v:=b.Clone(data[1:]); copy(&mut v, "Q"); println(1/(v[1]-32))"#,
        r#"v:=b.Clone(data[1:]); copy(&mut v, "Q"); println(1/(data[1]-97))"#,
        "x:=[]byte{1,255,0}; copy(&mut data[1:],x[1:]); x[1]=27; println(1/(data[1]-255))",
        "x:=[]byte{1,255,0}; copy(&mut data[1:],x[1:]); println(1/data[2])",
        "x:=[]byte{1,255,0}; saved:=b.Clone(data); copy(&mut data[1:],x[1:]); println(1/(saved[1]-97))",
    ] {
        reject(body, "E107");
    }
    for body in [
        r#"copy(&mut data[1:], "Z"); println(1/(data[1]-97))"#,
        r#"copy(&mut data[i:], "Z"); println(1/(data[1]-97))"#,
        "x:=[]byte{1,255,0}; copy(&mut data[1:],x[i:]); println(1/(data[1]-97))",
        "x:=make([]byte,i); copy(&mut data[1:],x); println(1/(data[1]-97))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn byte_transfers_retain_sparse_neighbors_and_forget_each_overwritten_value() {
    let bad = include_str!("../../../tests/fail/byte-copy-neighbor.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E107", 7));
    emit_llvm(&bad.replace("data[3]", "data[2]")).unwrap();
    for body in [
        r#"x:=make([]byte,4); copy(&mut x, "λ"); println(1/x[2])"#,
        r#"x:=make([]byte,4); copy(&mut x, "λ"); println(1/(x[1]-187))"#,
        r#"x:=make([]byte,4); x[3]=255; copy(&mut x[1:2],"λ"); println(1/(x[3]-255))"#,
        "x:=make([]byte,4); y:=make([]byte,3); y[1]=77; copy(&mut x[1:],y[1:]); y[1]=33; println(1/(x[1]-77))",
        "x:=make([]byte,4); x[1]=7; y:=make([]byte,1); copy(&mut x[1:3],y); println(1/x[1])",
        "x:=make([]byte,4); y:=make([]byte,1); y[0]=i; copy(&mut x[1:],y); println(1/x[2])",
        "x:=make([]byte,4); x[3]=17; y:=make([]byte,2); edit(&mut y[:1]); copy(&mut x[1:2],y[:1]); println(1/(x[3]-17))",
        r#"x:=make([]byte,1152921504606846975); copy(&mut x[1:],"a"); println(1/x[1152921504606846974])"#,
        "x:=make([]byte,1152921504606846975); y:=make([]byte,1152921504606846974); y[0]=77; copy(&mut x[1:],y); println(1/(x[1]-77))",
    ] {
        reject(body, "E107");
    }
    for body in [
        r#"x:=make([]byte,4); copy(&mut x[i:], "a"); println(1/x[1])"#,
        "x:=make([]byte,4); y:=make([]byte,1); y[0]=i; copy(&mut x[1:],y); println(1/x[1])",
        "x:=make([]byte,4); y:=make([]byte,2); edit(&mut y[:1]); copy(&mut x[1:2],y[:1]); println(1/x[1])",
        "x:=make([]byte,4); y:=make([]byte,1); y[0]=7; copy(&mut x[1:],y); println(1/x[1])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn sparse_byte_searches_follow_the_selected_window_in_search_order() {
    let bad = include_str!("../../../tests/fail/byte-sparse-search.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E104", 10));
    assert!(d
        .related
        .iter()
        .any(|(at, msg)| at.line == 9 && msg.contains("IndexByte returns -1")));
    emit_llvm(&bad.replace("data[2:4]", "data[2:5]")).unwrap();
    for body in [
        "x:=make([]byte,5); x[0]=9; x[1]=9; println(1/(b.IndexByte(x,0)-2))",
        "x:=make([]byte,5); x[4]=9; x[3]=9; println(1/(b.LastIndexByte(x,0)-2))",
        "x:=make([]byte,5); x[2]=255; x[4]=255; println(1/(b.IndexByte(x[1:],255)-1))",
        "x:=make([]byte,5); x[2]=255; x[4]=255; println(1/(b.LastIndexByte(x[1:],255)-3))",
        "x:=make([]byte,5); x[3]=255; v:=x[1:]; println(1/(b.LastIndexByte(v[1:3],255)-1))",
        "x:=make([]byte,5); x[3]=255; x[4]=i; println(1/(b.IndexByte(x,255)-3))",
        "x:=make([]byte,5); x[3]=255; x[0]=i; println(1/(b.LastIndexByte(x,255)-3))",
        "x:=make([]byte,5); x[1]=i; println(1/(b.LastIndexByte(x[2:],7)+1))",
        "x:=make([]byte,5); x[2]=7; saved:=b.Clone(x[1:]); x[2]=4; println(1/(b.IndexByte(saved,7)-1))",
        "x:=make([]byte,5); x[2]=7; saved:=b.Clone(x[1:]); x[2]=4; println(1/(b.IndexByte(x,7)+1))",
        "x:=make([]byte,3); x[0]=7; x[1]=7; x[2]=7; println(1/(b.LastIndexByte(x,0)+1))",
        "x:=make([]byte,1152921504606846975); x[0]=7; println(1/(b.LastIndexByte(x,0)-1152921504606846974))",
        "x:=make([]byte,1152921504606846975); x[0]=7; println(1/(b.LastIndexByte(x,7)))",
    ] {
        reject(body,"E107");
    }
    for body in [
        "x:=make([]byte,5); x[3]=255; x[1]=i; println(1/(b.IndexByte(x,255)-3))",
        "x:=make([]byte,5); x[3]=255; x[4]=i; println(1/(b.LastIndexByte(x,255)-3))",
        "x:=make([]byte,5); x[0]=i; println(1/b.IndexByte(x,0))",
        "x:=make([]byte,5); x[2]=i; println(1/(b.IndexByte(x,7)+1))",
        "x:=make([]byte,5); x[3]=255; println(1/(b.IndexByte(x,i)-3))",
        "x:=make([]byte,5); x[3]=255; println(1/(b.IndexByte(x[i:],255)-3))",
        "x:=make([]byte,5); x[3]=255; if flag { x[1]=255 }; println(1/(b.IndexByte(x,255)-3))",
        "x:=make([]byte,5); x[3]=255; x[3]=7; println(1/(b.LastIndexByte(x,255)-3))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn trim_space_stops_at_implicit_zeroes_and_respects_window_edges() {
    let bad = include_str!("../../../tests/fail/byte-sparse-trim.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line), ("E104", 10));
    assert!(d.message.contains("length 1"));
    emit_llvm(&bad.replace("mid[1]", "mid[0]")).unwrap();
    for body in [
        "x:=make([]byte,5,9); x[1]=32; x[3]=9; t:=b.TrimSpace(x[1:4]); println(1/(cap(t)-7))",
        "x:=make([]byte,5); x[1]=32; x[3]=9; t:=b.TrimSpace(x[1:4]); println(1/t[0])",
        "x:=make([]byte,5); x[0]=32; x[2]=i; x[4]=9; t:=b.TrimSpace(x); println(1/(len(t)-3))",
        "x:=make([]byte,5); x[0]=194; x[1]=160; x[3]=194; x[4]=160; t:=b.TrimSpace(x); println(1/(len(t)-1))",
        "x:=make([]byte,5); x[0]=194; x[1]=160; t:=b.TrimSpace(x[1:]); println(1/(len(t)-4))",
        "x:=make([]byte,5); x[3]=194; x[4]=160; t:=b.TrimSpace(x[:4]); println(1/(len(t)-4))",
        "x:=make([]byte,5); x[1]=226; x[2]=128; x[3]=128; t:=b.TrimSpace(x[1:4]); println(1/len(t))",
        "x:=make([]byte,5); x[2]=226; x[3]=128; x[4]=128; t:=b.TrimSpace(x); println(1/(len(t)-2))",
        "x:=make([]byte,5); x[1]=32; v:=b.Clone(x[1:4]); x[1]=255; t:=b.TrimSpace(v); println(1/(len(t)-2))",
        "x:=make([]byte,1152921504606846975); x[0]=32; x[1152921504606846974]=9; t:=b.TrimSpace(x); println(1/(len(t)-1152921504606846973))",
    ] {
        reject(body, "E107");
    }
    for body in [
        "x:=make([]byte,4); x[0]=i; t:=b.TrimSpace(x); println(1/(len(t)-4))",
        "x:=make([]byte,4); x[3]=i; t:=b.TrimSpace(x); println(1/(len(t)-4))",
        "x:=make([]byte,4); x[0]=194; x[1]=i; t:=b.TrimSpace(x); println(1/(len(t)-4))",
        "x:=make([]byte,4); x[2]=i; x[3]=160; t:=b.TrimSpace(x); println(1/(len(t)-4))",
        "x:=make([]byte,4); x[0]=32; t:=b.TrimSpace(x[i:]); println(1/(len(t)-3))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn partial_literals_hide_dynamic_stores_until_the_same_positions_are_replaced() {
    for body in [
        "data[0]=i; println(1/(data[1]-97))",
        "data[1]=i; println(1/b.IndexByte(data[:1],32))",
        "data[0]=i; p:=b.Clone(data[1:]); println(1/(p[0]-97))",
        "p:=b.Clone(data); data[1]=i; println(1/(p[1]-97))",
        "data[0]=i; p:=b.Clone(data); p[0]=32; println(1/b.IndexByte(p,32))",
        "data[0]=i; copy(&mut data[:1], \" \"); println(1/b.IndexByte(data,32))",
        "data[1]=i; data=append(data,0); println(1/data[3])",
        "data=append(data,i); println(1/(data[1]-97))",
        "data[2]=i; a:=b.Clone(data[:2]); a=append(a,9); println(1/(a[2]-9))",
        "x:=[]byte{32,97,1,98,32}; x[2]=i; t:=b.TrimSpace(x); println(1/(len(t)-3))",
    ] {
        reject(body, "E107");
    }
    for body in [
        "data[0]=i; println(1/(data[0]-32))",
        "data[0]=i; p:=b.Clone(data); data[0]=32; println(1/(p[0]-32))",
        "data[1]=i; p:=b.Clone(data[1:]); println(1/(p[0]-97))",
        "data[0]=i; data[2]=i; copy(&mut data[:1], \" \"); println(1/(data[2]-32))",
        "data[1]=i; println(1/(b.IndexByte(data,97)-1))",
        "data[0]=i; t:=b.TrimSpace(data); println(1/(len(t)-1))",
        "data=append(data,i); println(1/data[3])",
        "data[2]=i; a:=b.Clone(data[:2]); a=append(a,i); println(1/(a[2]-32))",
        "data[0]=i; x:=[]byte{0,1,2}; copy(&mut x,data); println(1/(x[0]-32))",
        "data[i]=0; println(1/(data[1]-97))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn copies_preserve_both_known_and_unknown_bytes_across_storage_kinds() {
    let bad = include_str!("../../../tests/fail/byte-copy-hole.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 8));
    emit_llvm(&bad.replace("dst[3] - 6", "dst[2] - 5")).unwrap();
    for dst in [
        "dst:=[]byte{9,1,2,3,8}",
        "dst:=make([]byte,5); dst[0]=9; dst[1]=1; dst[2]=2; dst[3]=3; dst[4]=8",
    ] {
        for src in [
            "src:=[]byte{11,4,5,6,22}; src[2]=i",
            "src:=make([]byte,5); src[1]=4; src[2]=i; src[3]=6",
        ] {
            let start =
                format!("{dst}; {src}; a:=&mut dst[1:]; copy(&mut a[:3],src[1:4]); src[1]=17;");
            for (at, value) in [(0, 9), (1, 4), (3, 6), (4, 8)] {
                reject(&format!("{start} println(1/(dst[{at}]-{value}))"), "E107");
            }
            for n in [0, 2, 5] {
                let body = format!("{start} println(1/(dst[2]-{n}))");
                emit_llvm(&program(&body)).unwrap_or_else(|e| panic!("{body}: {e}"));
            }
        }
    }
    for body in [
        "x:=make([]byte,2); copy(&mut data[1:],x); println(1/(data[0]-32))",
        "x:=make([]byte,2); copy(&mut data[1:],x); println(1/data[2])",
        "x:=[]byte{1}; edit(&mut x); copy(&mut data[1:],x[:1]); println(1/(data[2]-32))",
        "x:=[]byte{1,2,3}; x[1]=i; copy(&mut data,x); data[1]=42; println(1/(data[2]-3))",
        "x:=[]byte{1,2}; x[1]=i; copy(&mut data[1:],x); a:=b.Clone(data); data[1]=42; println(1/(a[1]-1))",
    ] { reject(body,"E107"); }
    for body in [
        // A call with the entire owner can change its descriptor. Giving
        // copy a bounded source recovers its extent, not the old contents.
        "x:=[]byte{1}; edit(&mut x); copy(&mut data[1:],x); println(1/(data[2]-32))",
        "x:=[]byte{1}; edit(&mut x); copy(&mut data[1:],x[:1]); println(1/(data[1]-97))",
        "x:=[]byte{1,2,3}; x[1]=i; copy(&mut data,x); x[1]=2; println(1/(data[1]-2))",
        "x:=[]byte{1,2}; x[1]=i; copy(&mut data[1:],x); a:=b.Clone(data); data[2]=2; println(1/(a[2]-2))",
        "x:=[]byte{1,2}; x[1]=i; copy(&mut data[i:],x); println(1/(data[1]-97))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn literal_joins_compare_relative_offsets_and_preserve_only_agreed_bytes() {
    let bad = include_str!("../../../tests/fail/byte-join.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 10));
    emit_llvm(&bad.replace("packet[1] - 22", "packet[2] - 33")).unwrap();
    for paths in [
        "if flag {data[0]=1}",
        "if flag {data[0]=1} else {data[2]=1}",
        "if flag {data[0]=i} else {data[2]=i}",
        "if flag {data=[]byte{1,97,2}}",
        "if flag {data=[]byte{1,97,2}} else {data=[]byte{2,97,1}}",
        "x:=[]byte{9,8,7,97,5,4}; if flag {data=b.Clone(x[2:5])}",
        "p:=b.Clone(data); if flag {p[2]=i; data=p}",
        "for i>0 {data[0]=i; i--}",
    ] {
        reject(&format!("{paths}; println(1/(data[1]-97))"), "E107");
        reject(&format!("{paths}; println(data[data[1]])"), "E104");
        reject(
            &format!("{paths}; println(1/b.IndexByte(data[1:2],97))"),
            "E107",
        );
    }
    for paths in [
        "if flag {data[1]=0}",
        "if flag {data[1]=i}",
        "if flag {data[1]=i} else {data[1]=97}",
        "x:=[]byte{9,97,7,8,5,4}; if flag {data=b.Clone(x[2:5])}",
        "if flag {data=[]byte{1,0,2,3}}",
        "if flag {data[1]=1} else {data[2]=1}",
        "if flag {data[1]=i}; if i>0 {data[0]=99}",
        "for i>0 {data[1]=i; i--}",
        "if flag {data[i]=99}",
    ] {
        let src = program(&format!("{paths}; println(1/(data[1]-97))"));
        emit_llvm(&src).unwrap_or_else(|d| panic!("{paths}: {d}"));
    }
}

#[test]
fn mixed_joins_align_sparse_and_literal_bytes_in_either_branch_order() {
    for setup in [
        "s:=make([]byte,3); s[1]=97",
        "s:=make([]byte,3); s[0]=i; s[1]=97",
        "raw:=make([]byte,1000000000); raw[999999998]=97; s:=b.Clone(raw[999999997:])",
    ] {
        for paths in [
            "if flag {data=s}",
            "var pick []byte; if flag {pick=s} else {pick=data}; data=pick",
            "var pick []byte; if flag {pick=data} else {pick=s}; data=pick",
        ] {
            let prefix = format!("{setup}; {paths};");
            reject(&format!("{prefix} println(1/(data[1]-97))"), "E107");
            emit_llvm(&program(&format!("{prefix} println(1/(data[0]-32))"))).unwrap();
        }
    }
    for body in [
        "x:=[]byte{0,1,2}; if flag {x=make([]byte,3)}; println(1/x[0])",
        "x:=make([]byte,3); if flag {x=[]byte{12,0,15}}; println(1/x[1])",
        "x:=[]byte{0,0,0}; for i>0 {x=make([]byte,3); x[0]=i; i--}; println(1/x[2])",
        "x:=make([]byte,3); if flag {y:=[]byte{11,0,1,2}; x=b.Clone(y[1:])}; println(1/x[0])",
    ] {
        reject(body, "E107");
    }
    for body in [
        "x:=make([]byte,3); if flag {x=[]byte{1,2,3}}; println(1/x[0])",
        "x:=make([]byte,3); if flag {x=[]byte{1,0,3}; x[1]=i}; println(1/x[1])",
        "x:=[]byte{0,0,0}; for i>0 {x=make([]byte,3); x[0]=i; i--}; println(1/x[0])",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn directional_searches_stop_at_the_first_unknown_in_the_selected_order() {
    let bad = include_str!("../../../tests/fail/byte-known-suffix.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 9));
    assert!(d.related[0].1.contains("bytes.LastIndexByte returns 2"));
    emit_llvm(&bad.replace("LastIndexByte", "IndexByte")).unwrap();
    for (first, last, needle) in [
        ("IndexByte", "LastIndexByte", "42"),
        ("Index", "LastIndex", "needle"),
        ("Index", "LastIndex", "one[1:2]"),
    ] {
        let setup =
            "x:=[]byte{42,1,42,3,4,42,6,42}; needle:=[]byte{42}; one:=make([]byte,3); one[1]=42;";
        for mutation in [
            "x[3]=i; x[4]=i",
            "if flag {x[3]=i} else {x[4]=i}",
            "x[4]=i; p:=b.Clone(x); x[4]=42; x=p",
        ] {
            for (name, want) in [(first, 1), (last, 4)] {
                let body=format!("{setup} {mutation}; outer:=x[1:]; sub:=outer[:6]; pos:=b.{name}(sub,{needle}); println(42/(pos-{want}))");
                reject(&body, "E107");
                emit_llvm(&program(&body.replace("42/(pos-", "42/(pos+"))).unwrap();
            }
        }
        for (name, unknown, want) in [(first, 1, 1), (first, 2, 1), (last, 5, 4), (last, 6, 4)] {
            let body = format!(
                "{setup} x[{unknown}]=i; pos:=b.{name}(x[1:7],{needle}); println(42/(pos-{want}))"
            );
            emit_llvm(&program(&body)).unwrap_or_else(|d| panic!("{body}: {d}"));
        }
    }
    for body in [
        "data[1]=i; println(42/(b.IndexByte(data,77)+1))",
        "data[1]=i; println(42/(b.LastIndexByte(data,77)+1))",
        "data[1]=i; println(42/(b.Count(data,data[:1])-2))",
        "data[1]=i; println(42/b.Index(data,data[1:2]))",
        "data[1]=i; println(42/b.IndexByte(data,i))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn byte_comparisons_stop_at_the_first_difference_or_unknown_element() {
    let bad = include_str!("../../../tests/fail/byte-prefix-order.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 10));
    assert!(d.related[0].1.contains("bytes.Compare returns 1"));
    emit_llvm(&bad.replace("data[2]", "data[0]")).unwrap();
    for init in [
        "x:=[]byte{99,0,128,0}; x[3]=i; y:=[]byte{0,127,255}",
        "x:=[]byte{99,0,128,0}; x[3]=i; y:=make([]byte,3); y[1]=127; y[2]=i",
        "x:=make([]byte,4); x[2]=128; x[3]=i; y:=[]byte{0,127,255}",
        "x:=make([]byte,4); x[2]=128; x[3]=i; y:=make([]byte,3); y[1]=127; y[2]=i",
    ] {
        let setup = format!("{init}; a:=x[1:]; child:=a[:3]; ");
        reject(
            &format!("{setup} println(1/(b.Compare(child,y)-1))"),
            "E107",
        );
        reject(
            &format!("{setup} println(1/(b.Compare(y,child)+1))"),
            "E107",
        );
        emit_llvm(&program(&format!("{setup} println(1/b.Compare(child,y))"))).unwrap();
    }
    for body in [
        "x:=make([]byte,1000000000); y:=make([]byte,1000000000); x[999999999]=1; println(1/(b.Compare(x,y)-1))",
        "x:=make([]byte,8); y:=[]byte{0,0,1}; x[2]=1; x[3]=i; println(1/(b.Compare(x,y)-1))",
        "x:=[]byte{0,0}; x[1]=i; println(1/(b.Compare(x[:1],x)+1))",
        "x:=make([]byte,3); x[2]=2; y:=[]byte{0,0,2}; println(1/b.Compare(x,y))",
    ] { reject(body,"E107"); }
    for body in [
        "x:=make([]byte,4); x[0]=i; x[2]=3; y:=make([]byte,4); println(1/(b.Compare(x,y)-1))",
        "x:=[]byte{0,2,3}; y:=b.Clone(x); x[0]=i; println(1/b.Compare(x,y))",
        "x:=make([]byte,4); x[0]=i; y:=[]byte{0,0,1}; println(1/(b.Compare(x,y)+1))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}

#[test]
fn partial_pattern_searches_require_a_complete_match_in_the_known_span() {
    let bad = include_str!("../../../tests/fail/byte-pattern-suffix.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(emit_llvm(bad).unwrap_err(), d);
    assert_eq!((d.code, d.span.line), ("E107", 10));
    assert!(d.related[0].1.contains("bytes.LastIndex returns 3"));
    emit_llvm(&bad.replace("at - 3", "at - 2")).unwrap();
    for (setup, needle, last) in [
        (
            "x:=[]byte{77,255,255,255,255,0,255,255,255,255,77}; p:=[]byte{1,255,255,255,2}",
            "p[1:4]",
            6,
        ),
        (
            "x:=[]byte{77,0,0,0,0,1,0,0,0,0,77}; p:=make([]byte,3)",
            "p",
            6,
        ),
        ("x:=[]byte{77,1,2,1,2,0,1,2,1,2,77}; p:=[]byte{1,2}", "p", 7),
    ] {
        for update in [
            "x[5]=i",
            "if flag {x[5]=i}",
            "x[5]=i; saved:=b.Clone(x); x[5]=9; x=saved",
        ] {
            let start = format!("{setup}; {update}; v:=x[1:]; sub:=v[:9];");
            reject(&format!("{start} println(1/b.Index(sub,{needle}))"), "E107");
            reject(
                &format!("{start} println(1/(b.LastIndex(sub,{needle})-{last}))"),
                "E107",
            );
        }
    }
    for body in [
        "x:=[]byte{1,2,3,1,2,3}; x[1]=i; p:=[]byte{1,2,3}; println(1/(b.Index(x,p)-3))",
        "x:=[]byte{1,2,3,1,2,3}; x[4]=i; p:=[]byte{1,2,3}; println(1/b.LastIndex(x,p))",
        "x:=[]byte{1,2,3}; x[1]=i; p:=[]byte{1,2,3}; println(1/(b.Index(x,p)+1))",
        "x:=[]byte{1,2,3}; x[1]=i; p:=[]byte{1,2,3}; println(1/(b.LastIndex(x,p)+1))",
        "x:=[]byte{1,2,3,1,2,3}; x[4]=i; p:=[]byte{1,2,3}; println(1/(b.Count(x,p)-1))",
        "x:=[]byte{1,2,3,1,2,3}; x[4]=i; p:=[]byte{1,2,3}; p[0]=i; println(1/b.Index(x,p))",
    ] {
        emit_llvm(&program(body)).unwrap_or_else(|d| panic!("{body}: {d}"));
    }
}
