use gownc::{check, emit_llvm};

fn source(body: &str) -> String {
    format!(
        r#"package main
import ("bytes"; "strings"; "io"; "bufio")
func use(r &mut io.Reader) {{ var data []byte; r.Read(&mut data) }}
func pair(a, b &mut bytes.Reader) {{}}
func main() {{
    data:=[]byte{{1,2,3}}
    text:="hello"
    {body}
}}"#
    )
}

fn reject(src: &str, code: &str) {
    let err = check(src).expect_err(src);
    assert_eq!(err.code, code, "{src}: {err}");
    assert_eq!(emit_llvm(src).unwrap_err(), err);
}

#[test]
fn readers_mutate_their_own_positions_while_borrowing_input() {
    let example = include_str!("../../../tests/pass/go-readers.gown");
    let ir = emit_llvm(example).unwrap();
    assert_eq!(ir.matches("%cursor = type").count(), 1);
    let bad = include_str!("../../../tests/fail/reader-source.gown");
    reject(bad, "E201");
    assert_eq!(check(bad).unwrap_err().span.line, 8);
    for body in [
        "r:=bytes.NewReader(data); use(&mut r); data[0]=1",
        "r:=bytes.NewReader(data); t:=bytes.NewReader(data); pair(&mut r,&mut t); println(data[0]); r.ReadByte(); t.ReadRune()",
        "r:=bytes.NewReader(data[1:]); p:=&mut r; p.ReadByte(); data[2]=0",
        "r:=strings.NewReader(text); println(text); r.ReadRune(); text=\"ok\"",
        "r:=strings.NewReader(\"hello\"); s:=bufio.NewScanner(&mut r); s.Scan()",
        "r:=bytes.NewReader(data); s:=bufio.NewScanner(&mut r); println(data[0]); s.Scan()",
    ] {
        emit_llvm(&source(body)).unwrap_or_else(|e|panic!("{body}: {e}"));
    }
}

#[test]
fn reborrows_and_scanners_keep_the_reader_input_live() {
    for (body, code) in [
        ("r:=bytes.NewReader(data); data[0]=1; use(&mut r)", "E201"),
        (
            "r:=bytes.NewReader(data[1:]); p:=&mut r; data[2]=0; p.ReadByte()",
            "E201",
        ),
        (
            "r:=bytes.NewReader(data); s:=bufio.NewScanner(&mut r); data[1]=0; s.Scan()",
            "E201",
        ),
        (
            "r:=bytes.NewReader(data); s:=bufio.NewScanner(&mut r); r.ReadByte(); s.Scan()",
            "E201",
        ),
        ("r:=bytes.NewReader(data); pair(&mut r,&mut r)", "E201"),
        ("r:=bytes.NewReader(data); r.Read(&mut data)", "E201"),
        ("r:=bytes.NewReader(data); r.ReadAt(&mut data,0)", "E201"),
        (
            "r:=strings.NewReader(text); text=\"ok\"; r.ReadRune()",
            "E201",
        ),
        (
            "r:=strings.NewReader(text); moved:=text; r.ReadRune()",
            "E201",
        ),
        ("moved:=data; r:=bytes.NewReader(data); r.Len()", "E204"),
        (
            "r:=bytes.NewReader(data); other:=r; other.ReadRune()",
            "E205",
        ),
        ("r:=strings.NewReader(strings.Clone(text)); r.Len()", "E205"),
        (
            "r:=bytes.NewReader(data); dst:=make([]byte,2); r.ReadAt(dst,0)",
            "E203",
        ),
    ] {
        reject(&source(body), code);
    }
}
