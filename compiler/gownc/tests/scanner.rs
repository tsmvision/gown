// Copyright 2016 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license in
// ../src/llvm/scheduler/LICENSE and ../src/llvm/scheduler/PATENTS.
// Adapted from Go 1.27.5 src/cmd/compile/internal/syntax/scanner_test.go.
use gownc::{check, emit_llvm, format_files};

#[test]
fn token_boundaries_survive_formatting_and_borrowing() {
    let src = include_str!("../../../tests/pass/go-tokens.gown");
    let source = src.trim_end();
    for variant in [src.to_owned(), source.to_owned(), src.replace('\n', "\r\n")] {
        let before = emit_llvm(&variant).unwrap();
        let fmt = format_files(&[&variant]).unwrap();
        assert!(fmt[0].contains("1_000") && fmt[0].contains("1_2.5_0e+0_1"));
        assert_eq!(before, emit_llvm(&fmt[0]).unwrap());
        assert_eq!(fmt, format_files(&[&fmt[0]]).unwrap());
    }
    for value in ["1_000", "1_000.000_1", "10e+1_2", ".1_2", "1_2.", "0_466"] {
        let text = format!("package main\nfunc main() {{ println({value}) }}");
        check(&text).unwrap_or_else(|d| panic!("{text}: {d}"));
    }
}

#[test]
fn a_bad_separator_or_newline_points_to_original_input() {
    let src = include_str!("../../../tests/fail/number-separator.gown");
    for number in ["1__0", "0466_", "1_.", "0._1", "2.7_e0", "10e+12_", "1e_1"] {
        let bad = src.replace("1__0", number);
        let d = check(&bad).unwrap_err();
        assert_eq!(d, emit_llvm(&bad).unwrap_err());
        assert_eq!(
            (d.code, d.span.line, d.span.column),
            ("E001", 4, 13 + number.find('_').unwrap())
        );
        assert!(d.message.contains("separator"));
    }
    let bad = include_str!("../../../tests/fail/signature-newline.gown");
    let d = check(bad).unwrap_err();
    assert_eq!(d, emit_llvm(bad).unwrap_err());
    assert_eq!((d.code, d.span.line, d.span.column), ("E002", 3, 12));
    assert!(d.message.contains("newline"));
    assert_eq!(d.related[0].0.column, 11);
    assert!(d.help.unwrap().contains("same line"));
}
