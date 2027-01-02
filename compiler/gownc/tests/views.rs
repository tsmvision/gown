use gownc::{check, emit_llvm};

fn program(body: &str) -> String {
    format!(
        r#"package main
import "bytes"
func view(x &[]byte) &[]byte {{ return x }}
func peek(b &bytes.Buffer) &[]byte {{ return view(b.Bytes()) }}
func both(x &[]byte, b &mut bytes.Buffer) {{}}
func main() {{ var b bytes.Buffer; b.WriteString("ok"); {body} }}"#
    )
}

fn reject(src: &str, code: &str) {
    let e = check(src).expect_err(src);
    assert_eq!(e.code, code, "{src}: {e}");
    assert_eq!(emit_llvm(src).unwrap_err().to_string(), e.to_string());
}

#[test]
fn returned_views_track_the_receiver_to_last_use() {
    for body in [
        "v := peek(b); println(v[0]); b.Reset()",
        "v := peek(b); if true { println(len(v)) } else { b.Reset() }",
        "saved := bytes.Clone(peek(b)); b.Reset(); println(saved[0])",
        "r := &mut b; v := peek(r); println(len(v)); r.Reset()",
        "println(len(view(peek(b)))); b.Reset()",
    ] {
        check(&program(body)).unwrap();
    }
    for body in [
        "v := peek(b); b.Reset(); println(len(v))",
        "v := view(peek(b)); other := b; println(v[0])",
        "v := peek(b); for true { println(len(v)); b.Reset() }",
        "r := &mut b; v := peek(r); r.Reset(); println(len(v))",
        "both(peek(b), &mut b)",
    ] {
        reject(&program(body), "E201");
    }
    reject(&program("v := peek(b); v[0]++"), "E202");
    reject(&program("other := b; peek(b)"), "E204");
}

#[test]
fn borrowed_results_need_exactly_one_surviving_input() {
    for decl in [
        "bad() &[]byte { var b bytes.Buffer; return peek(b) }",
        "bad(b bytes.Buffer) &[]byte { return b.Bytes() }",
        "bad(x &[]byte) &[]byte { a := bytes.Clone(x); return view(a) }",
        "bad(x, y &[]byte) &[]byte { return x }",
        "bad(x &[]byte) &mut []byte { return x }",
        "bad(x &[]byte) []byte { return view(x) }",
        "bad(x &[]byte) &[]byte { if true { return x }; var a []byte; return a[:] }",
    ] {
        reject(&format!("{}\nfunc {decl}", program("")), "E205");
    }
    reject(&program("b.WriteString(1)"), "E102");
    reject(&program(r#"r := &b; r.WriteString("x")"#), "E203");
}

#[test]
fn returned_slices_work_for_both_element_types() {
    let src = "package main
func pass(a &mut []int) &[]int { a[0]++; return a[:] }
func main() { a := []int{1}; v := pass(&mut a); println(v[0]); a[0]++ }";
    let ir = emit_llvm(src).unwrap();
    assert!(ir.contains("call %buf @gown.pass("));
    assert!(ir.contains("load %buf, ptr %a0, align 8"));
    assert!(ir.contains("ret %buf %result"));
    assert!(!ir.contains("ret ptr %a0"));
    reject(
        &src.replace("println(v[0]); a[0]++", "a[0]++; println(v[0])"),
        "E201",
    );
    reject(&src.replace("&[]int {", "&[]byte {"), "E103");
}

#[test]
fn returned_descriptors_are_caller_locals_and_retain_the_origin() {
    let s = include_str!("../../../tests/pass/view-results.gown");
    let ir = emit_llvm(s).unwrap();
    assert!(ir.contains("define internal %buf @gown.pass("));
    let main = ir.split_once("define i32 @main()").unwrap().1;
    let (entry, body) = main.split_once("br label").unwrap();
    assert!(entry.contains("%view"));
    assert!(body.contains("call %buf @gown.pass("));
    assert!(!body.contains("alloca"));
    reject(
        &s.replace("println(next[1])", "data[0]++; println(next[1])"),
        "E201",
    );
    reject(
        &s.replace("return read(v)", "var local []byte; return read(local)"),
        "E205",
    );
}

#[test]
fn buffer_writes_track_lengths_and_require_an_exclusive_receiver() {
    let example = include_str!("../../../tests/pass/go-buffer-write.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("@gown.bytes.Buffer.Write("));
    assert!(ir.contains("@gown.hex.dumper.Write("));
    let bad = include_str!("../../../tests/fail/buffer-truncate.gown");
    reject(bad, "E104");
    assert_eq!(check(bad).unwrap_err().span.line, 9);
    for (body, code) in [
        ("b.WriteByte(-1)", "E105"),
        ("b.WriteByte(256)", "E105"),
        ("b.Truncate(-1)", "E104"),
        ("b.Truncate(3)", "E104"),
        ("b.Truncate(1); v:=b.Bytes(); println(v[1])", "E104"),
        (
            "data:=[]byte{1,2}; b.Write(data); v:=b.Bytes(); println(v[4])",
            "E104",
        ),
        ("n,err:=b.WriteString(\"λ\"); b.Truncate(n+3)", "E104"),
        ("v:=b.Bytes(); b.WriteByte(0); println(len(v))", "E201"),
        ("b.Write(b.Bytes())", "E201"),
        ("other:=b; b.WriteByte(0)", "E204"),
        ("r:=&b; r.Truncate(1)", "E203"),
    ] {
        reject(&program(body), code);
    }
    for body in [
        "b.Truncate(b.Len()); b.WriteByte(255)",
        "v:=bytes.Clone(b.Bytes()); b.Write(v)",
        "s:=\"λ\"; n,err:=b.WriteString(s); b.Truncate(n); println(s)",
    ] {
        emit_llvm(&program(body)).unwrap();
    }
}

#[test]
fn buffer_reads_keep_the_view_and_remaining_data_separate() {
    let example = include_str!("../../../tests/pass/go-buffer-read.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("@gown.bytes.Buffer.Read("));
    let bad = include_str!("../../../tests/fail/buffer-next-loan.gown");
    reject(bad, "E201");
    assert_eq!(check(bad).unwrap_err().span.line, 8);
    for (body, code) in [
        ("b.Next(-1)", "E104"),
        ("p:=b.Next(1); println(p[1])", "E104"),
        ("p:=b.Next(9); println(p[2])", "E104"),
        ("b.Next(1); b.Truncate(2)", "E104"),
        ("b.ReadByte(); b.Truncate(2)", "E104"),
        ("d:=make([]byte,1); b.Read(&mut d); b.Truncate(2)", "E104"),
        ("d:=make([]byte,1); b.Read(d)", "E203"),
        ("p:=b.Next(1); b.ReadByte(); println(len(p))", "E201"),
        ("p:=b.Next(1); p[0]=0", "E202"),
        (
            "s:=[]byte{42}; r:=bytes.NewBuffer(s); println(s[0])",
            "E204",
        ),
        (
            "s:=[]byte{42}; r:=bytes.NewBuffer(s); r.Truncate(2)",
            "E104",
        ),
        ("r:=bytes.NewBufferString(\"λ\"); r.Truncate(3)", "E104"),
    ] {
        reject(&program(body), code);
    }
    for body in [
        "v:=b.Next(2); println(v[1]); b.Reset()",
        "v:=b.Next(9); println(v[1]); b.WriteByte(1)",
        "b.Next(2); b.UnreadByte(); b.Truncate(1)",
        "b.ReadByte(); other:=b; other.UnreadByte()",
    ] {
        emit_llvm(&program(body)).unwrap();
    }
}

#[test]
fn buffer_delimiters_and_string_boundaries_are_checked_before_lowering() {
    let only_bytes = emit_llvm(&program("b.ReadRune(); b.UnreadRune()")).unwrap();
    assert!(only_bytes.contains("@gown.bytes.decodeLastBuffered("));
    // The buffer calls one linked UTF-8 implementation. Its import still
    // belongs to bytes and cannot be used by the caller without an import.
    assert_eq!(
        only_bytes
            .matches("define internal { i64, i64 } @gown.utf8.DecodeLastRune(")
            .count(),
        1
    );
    assert!(!only_bytes.contains("@gown.bytes.utf8.DecodeLastRune("));
    reject(&program("utf8.DecodeLastRune(b.Bytes())"), "E101");
    let example = include_str!("../../../tests/pass/go-buffer-text.gown");
    let ir = emit_llvm(example).unwrap();
    assert!(ir.contains("@gown.bytes.Buffer.WriteRune("));
    let partial = include_str!("../../../tests/fail/buffer-text.gown");
    reject(partial, "E105");
    assert_eq!(check(partial).unwrap_err().span.line, 8);
    for (body, code) in [
        ("b.ReadBytes(256)", "E105"),
        ("b.ReadString(-1)", "E105"),
        ("b.Reset(); b.WriteByte(0); b.String()", "E105"),
        ("s:=[]byte{254}; x:=bytes.NewBuffer(s); x.String()", "E105"),
        ("b.WriteRune(955); b.Truncate(5)", "E104"),
        ("v:=b.Bytes(); b.ReadRune(); println(len(v))", "E201"),
        ("v:=b.Bytes(); b.ReadString(10); println(len(v))", "E201"),
        ("r:=&b; r.UnreadRune()", "E203"),
    ] {
        reject(&program(body), code);
    }
    for body in [
        "s:=b.String(); b.Reset(); println(s)",
        "s:=[]byte{0}; x:=bytes.NewBuffer(s); x.ReadBytes(0)",
        "s:=[]byte{255}; x:=bytes.NewBuffer(s); x.ReadString(10)",
        "b.WriteRune(955); b.Truncate(4)",
    ] {
        emit_llvm(&program(body)).unwrap();
    }
}

#[test]
fn buffer_transfers_guard_both_receivers_and_share_error_identity() {
    let example = include_str!("../../../tests/pass/go-buffer-transfer.gown");
    let ir = emit_llvm(example).unwrap();
    assert_eq!(
        ir.matches("define internal %error @gown.internal.io.ErrShortWrite(")
            .count(),
        1
    );
    let renamed = example
        .replace("\"io\"", "streams \"io\"")
        .replace("io.", "streams.");
    assert_eq!(emit_llvm(&renamed).unwrap(), ir);
    let bad = include_str!("../../../tests/fail/buffer-self-copy.gown");
    reject(bad, "E201");
    assert_eq!(check(bad).unwrap_err().span.line, 7);
    reject(&bad.replace("WriteTo", "ReadFrom"), "E201");
    for (body, code) in [
        ("var dst bytes.Buffer; b.WriteTo(dst)", "E203"),
        ("var r bytes.Buffer; b.ReadFrom(r)", "E203"),
        (
            "var dst bytes.Buffer; v:=b.Bytes(); b.WriteTo(&mut dst); println(len(v))",
            "E201",
        ),
        (
            "var r bytes.Buffer; v:=r.Bytes(); b.ReadFrom(&mut r); println(len(v))",
            "E201",
        ),
        ("var r bytes.Buffer; alt:=r; b.ReadFrom(&mut r)", "E204"),
    ] {
        reject(&program(body), code);
    }
}

#[test]
fn length_measures_owners_once_without_extending_a_borrow() {
    let example = include_str!("../../../tests/pass/go-length-temp.gown");
    let ir = emit_llvm(example).unwrap();
    assert_eq!(ir.matches("call %buf @gown.fresh(").count(), 2);
    let bad = include_str!("../../../tests/fail/length-temp-cap.gown");
    reject(bad, "E102");
    assert!(check(bad)
        .unwrap_err()
        .message
        .contains("cap is undefined for strings"));
    for body in [
        "s:=\"ab\"; println(len(s+\"c\")); println(s)",
        "println(len(bytes.Clone(b.Bytes()))); b.Reset()",
        "println(len(make(map[string]int)))",
        "println(cap(make(chan int, 3)))",
        "println(len(make([]string, 0, 1)))",
        "println(len([]string{\"one\"}))",
    ] {
        emit_llvm(&program(body)).unwrap();
    }
    for (body, code) in [
        ("println(len(make([]string, 1)))", "E209"),
        ("println(len(b.ReadByte()))", "E102"),
        ("println(len(b.Len()))", "E102"),
        ("println(cap(make(map[string]int)))", "E102"),
        ("other:=b; println(len(b.String()))", "E204"),
        (
            "v:=b.Bytes(); println(len(b.Next(1))); println(len(v))",
            "E201",
        ),
        (
            "data:=make([]byte,2); println(data[len(b.String())])",
            "E104",
        ),
    ] {
        reject(&program(body), code);
    }
}

#[test]
fn borrowed_fields_survive_interface_dispatch_and_slicing() {
    let src = include_str!("../../../tests/pass/view-origin.gown");
    check(src).unwrap();
    emit_llvm(src).unwrap();
    reject(
        &src.replace(
            "println(result[0])",
            "packet.Data = []byte{0}\n    println(result[0])",
        ),
        "E201",
    );
    reject(
        &src.replace(
            "println(totals[1])",
            "saved := totals[0:1]\n    packet.Counts = []int{1}\n    println(saved[0])",
        ),
        "E201",
    );
    reject(
        &src.replace("counts(p &Packet) &[]int", "counts(p &Packet) &[]byte"),
        "E103",
    );
    reject(
        &format!("{src}\nfunc bad(p Packet) &[]byte {{ return p.Data }}"),
        "E205",
    );
}

#[test]
fn result_origins_are_reported_even_when_the_caller_comes_first() {
    let src = include_str!("../../../tests/fail/view-ambiguous.gown");
    let err = check(src).unwrap_err();
    assert_eq!(err, emit_llvm(src).unwrap_err());
    assert_eq!((err.code, err.span.line), ("E205", 10));
    assert!(err.related[0].1.contains("left"));
    assert!(err.related[1].1.contains("right"));
    assert!(err.help.is_some());

    let src = include_str!("../../../tests/fail/view-receiver.gown");
    let err = check(src).unwrap_err();
    assert_eq!(err, emit_llvm(src).unwrap_err());
    assert_eq!((err.code, err.span.line), ("E205", 18));
    assert_eq!(err.related[0].0.line, 17);
    assert!(err.message.contains("local"));

    let src = "package main\ntype Source interface { Read(extra &[]byte) &[]byte }\nfunc main() {}";
    let err = check(src).unwrap_err();
    assert_eq!(err, emit_llvm(src).unwrap_err());
    assert_eq!(err.code, "E205");
    assert!(err.related[0].1.contains("extra"));
}
