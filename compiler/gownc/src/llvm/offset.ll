; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style license.
; Adapted from go1.27.5 src/io/io.go. See src/slices/LICENSE and PATENTS.
; Keep the projected WriterAt, base and relative position in the owner.
%io.offset = type { ptr, i64, i64 }

define internal %io.offset @gown.io.NewOffsetWriter(ptr %target, i64 %base) {
  %a = insertvalue %io.offset zeroinitializer, ptr %target, 0
  %r = insertvalue %io.offset %a, i64 %base, 1
  ret %io.offset %r
}

define internal { i64, %error } @gown.io.OffsetWriter.WriteAt(ptr %w, ptr %data, i64 %pos) {
  %state = load %io.offset, ptr %w, align 8
  %target = extractvalue %io.offset %state, 0
  %base = extractvalue %io.offset %state, 1
  %result = call { i64, %error } @gown.io.offsetWrite(ptr %target, ptr %data, i64 %base, i64 %pos)
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.io.OffsetWriter.Write(ptr %w, ptr %data) {
  %cursor = getelementptr %io.offset, ptr %w, i32 0, i32 2
  %pos = load i64, ptr %cursor, align 8
  %result = call { i64, %error } @gown.io.OffsetWriter.WriteAt(ptr %w, ptr %data, i64 %pos)
  %n = extractvalue { i64, %error } %result, 0
  %next = add i64 %pos, %n
  store i64 %next, ptr %cursor, align 8
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.io.OffsetWriter.Seek(ptr %w, i64 %delta, i64 %whence) {
  %state = load %io.offset, ptr %w, align 8
  %base = extractvalue %io.offset %state, 1
  %pos = extractvalue %io.offset %state, 2
  %result = call { i64, %error } @gown.io.offsetSeek(i64 %base, i64 %pos, i64 %delta, i64 %whence)
  %new = extractvalue { i64, %error } %result, 0
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  %next = select i1 %ok, i64 %new, i64 %pos
  %cursor = getelementptr %io.offset, ptr %w, i32 0, i32 2
  store i64 %next, ptr %cursor, align 8
  ret { i64, %error } %result
}
