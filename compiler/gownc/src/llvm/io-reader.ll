; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/io/io.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; The input and optional writer stay in the creating frame. A null writer
; selects a limited reader, whose remaining count can only decrease.
%io.reader = type { ptr, ptr, i64 }

define internal %io.reader @gown.io.LimitReader(ptr %src, i64 %count) {
  %a = insertvalue %io.reader zeroinitializer, ptr %src, 0
  %result = insertvalue %io.reader %a, i64 %count, 2
  ret %io.reader %result
}

define internal %io.reader @gown.io.TeeReader(ptr %src, ptr %writer) {
  %a = insertvalue %io.reader zeroinitializer, ptr %src, 0
  %result = insertvalue %io.reader %a, ptr %writer, 1
  ret %io.reader %result
}

define internal { i64, %error } @gown.io.streamReader.Read(ptr %reader, ptr %dst) {
entry:
  %state = load %io.reader, ptr %reader, align 8
  %src = extractvalue %io.reader %state, 0
  %writer = extractvalue %io.reader %state, 1
  %limited = icmp eq ptr %writer, null
  br i1 %limited, label %limit, label %tee
limit:
  %count = extractvalue %io.reader %state, 2
  %result = call { i64, %error } @gown.io.readLimited(ptr %src, ptr %dst, i64 %count)
  %n = extractvalue { i64, %error } %result, 0
  %rest = sub i64 %count, %n
  %remaining = getelementptr %io.reader, ptr %reader, i32 0, i32 2
  store i64 %rest, ptr %remaining, align 8
  ret { i64, %error } %result
tee:
  %pair = call { i64, %error } @gown.io.readTee(ptr %src, ptr %writer, ptr %dst)
  ret { i64, %error } %pair
}
