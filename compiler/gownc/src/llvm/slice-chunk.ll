; Copyright 2024 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style license.
; Adapted from go1.27.5 src/slices/iter.go. See src/slices/LICENSE and PATENTS.
define internal void @gown.internal.checkChunk(i64 %step) {
  %valid = icmp sgt i64 %step, 0
  call void @buf.check(i1 %valid)
  ret void
}

define internal %buf @gown.internal.chunkView(ptr %input, i64 %pos, i64 %step, i64 %width) {
  %owner = load %buf, ptr %input, align 8
  %len = extractvalue %buf %owner, 1
  %left = sub i64 %len, %pos
  %short = icmp ult i64 %left, %step
  %count = select i1 %short, i64 %left, i64 %step
  %end = add i64 %pos, %count
  %part = call %buf @buf.slice(ptr %input, i64 %pos, i64 %end, i64 %width)
  %clipped = insertvalue %buf %part, i64 %count, 2
  ret %buf %clipped
}
