// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// go1.0.1 src/pkg/unicode/letter.go and tables.go (Unicode 6.0.0).
// See upstream/go1.0.1/LICENSE and PATENTS. Keep this independent of the
// host compiler's Unicode version.

use crate::unicode::{DIGIT, LETTER};

pub(super) fn letter_or_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    in_table(c as u32, LETTER) || in_table(c as u32, DIGIT)
}

fn in_table(r: u32, table: &[(u32, u32, u32)]) -> bool {
    let i = table.partition_point(|&(_, hi, _)| hi < r);
    match table.get(i) {
        Some(&(lo, _, stride)) => r >= lo && (r - lo) % stride == 0,
        None => false,
    }
}
