use gownc::{check, emit_llvm};

fn reject(src: &str, code: &str) {
    let diagnostic = check(src).expect_err(src);
    assert_eq!(diagnostic.code, code, "{src}: {diagnostic}");
    assert_eq!(emit_llvm(src).unwrap_err(), diagnostic);
}

#[test]
fn stream_constructors_accept_only_their_own_named_encodings() {
    let invalid = include_str!("../../../tests/fail/base64-alphabet.gown");
    reject(invalid, "E102");
    let d = check(invalid).unwrap_err();
    assert_eq!((d.span.line, d.span.column), (11, 27));
    assert!(d.message.contains("base64 encoding"));
    for selected in ["0", "8", "base64.HexEncoding", "base64.Unknown", "nil"] {
        reject(&invalid.replace("base32.StdEncoding", selected), "E102");
    }
    let reader = include_str!("../../../tests/fail/base32-reader-loan.gown");
    for selected in ["0", "base32.RawStdEncoding", "base32.URLEncoding"] {
        reject(&reader.replace("base32.StdEncoding", selected), "E102");
    }
}

#[test]
fn stream_borrows_last_through_the_final_use() {
    let reader = include_str!("../../../tests/fail/base32-reader-loan.gown");
    let writer = include_str!("../../../tests/fail/base64-writer-loan.gown");
    for src in [reader, writer] {
        reject(src, "E201");
        assert_eq!(check(src).unwrap_err().span.line, 12);
    }
    let good = writer.replace(
        "dst.Write(data)\n\tencoder.Write(data)",
        "encoder.Write(data)\n\tencoder.Close()\n\tdst.Write(data)",
    );
    check(&good).unwrap();
    reject(&good.replace("&mut dst", "dst"), "E203");
    reject(
        &good.replace("encoder.Close()", "other := encoder; other.Close()"),
        "E205",
    );
    reject(
        &good.replace("encoder.Close()", "defer encoder.Close()"),
        "E206",
    );
    let done = reader.replace(
        "src.Read(&mut dst)\n\tdecoder.Read(&mut dst)",
        "decoder.Read(&mut dst)\n\tsrc.Read(&mut dst)",
    );
    check(&done).unwrap();
    reject(&done.replace("&mut src", "src"), "E203");
}

#[test]
fn all_alphabets_keep_their_identity_across_package_aliases() {
    let program = include_str!("../../../tests/pass/go-block-stream.gown");
    let ir = emit_llvm(program).unwrap();
    for (pkg, count) in [("base64", 4), ("base32", 2)] {
        for variant in 0..count {
            for op in ["NewEncoder", "NewDecoder"] {
                let call = format!("@gown.{pkg}.{op}(i64 {variant}, ptr ");
                assert!(ir.contains(&call), "{call}");
            }
        }
    }
    let renamed = program
        .replace("b \"encoding/base64\"", "radix \"encoding/base64\"")
        .replace("b.", "radix.");
    assert!(
        emit_llvm(&renamed).unwrap() == ir,
        "package alias changed IR"
    );
}
