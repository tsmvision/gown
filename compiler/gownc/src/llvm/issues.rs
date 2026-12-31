// Copyright 2018 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapt Go 1.27.5 src/errors/wrap.go, as. The single %w cause survives
// wrapping in the first slot of %error. Only decoder-generated addresses
// can be assigned to a json.DecodeError. See scheduler/LICENSE and PATENTS.
use super::*;

#[derive(Default)]
pub(super) struct Issues(Vec<(String, String)>);

impl Issues {
    pub(super) fn literal(&mut self, header: &mut String, text: &str, seq: &mut usize) -> String {
        // Compiler-private literals carry the field path separately so
        // retaining a typed error never retains the input or allocates.
        // Paths may include any number of '|' characters in JSON field tags.
        let (kind, rest) = text.split_once('|').unwrap();
        let (path, message) = rest.rsplit_once('|').unwrap();
        let code = match kind {
            "missing" => 1,
            "value" => 2,
            _ => 3,
        };
        let cause = text_constant(header, message, seq);
        let p = text_constant(header, path, seq);
        let descriptor = format!("@.decode.{}", self.0.len());
        writeln!(
            header,
            "{descriptor} = private constant {{ptr,i64,i64}} {{ptr {p}, i64 {}, i64 {code}}}",
            path.len()
        )
        .unwrap();
        self.0.push((cause.clone(), descriptor));
        format!("ptr {cause}, i64 {}", message.len())
    }
    pub(super) fn emit(&self, out: &mut String) {
        out.push_str("define internal i64 @gown.errors.As(%error %err, ptr %target) {\n  %cause = extractvalue %error %err, 0\n");
        for (i, (cause, info)) in self.0.iter().enumerate() {
            writeln!(
                out,
                "  %same{i} = icmp eq ptr %cause, {cause}
  br i1 %same{i}, label %found{i}, label %next{i}
found{i}:
  store ptr {info}, ptr %target, align 8
  ret i64 1
next{i}:"
            )
            .unwrap();
        }
        out.push_str("  ret i64 0\n}\n");
    }
}
