; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/io/io.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; ReaderAt reference, absolute base, length, relative cursor.
%io.section = type { ptr, i64, i64, i64 }

define internal %io.section @gown.io.NewSectionReader(ptr %src, i64 %base, i64 %length) {
  %a = insertvalue %io.section zeroinitializer, ptr %src, 0
  %b = insertvalue %io.section %a, i64 %base, 1
  %c = insertvalue %io.section %b, i64 %length, 2
  ret %io.section %c
}

define internal i64 @gown.io.SectionReader.Size(ptr %r) {
  %size = getelementptr %io.section, ptr %r, i32 0, i32 2
  %n = load i64, ptr %size, align 8
  ret i64 %n
}

define internal { i64, %error } @gown.io.SectionReader.ReadAt(ptr %r, ptr %dst, i64 %pos) {
  %state = load %io.section, ptr %r, align 8
  %src = extractvalue %io.section %state, 0
  %base = extractvalue %io.section %state, 1
  %length = extractvalue %io.section %state, 2
  %result = call { i64, %error } @gown.io.sectionRead(ptr %src, ptr %dst, i64 %base, i64 %pos, i64 %length)
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.io.SectionReader.Read(ptr %r, ptr %dst) {
  %offset = getelementptr %io.section, ptr %r, i32 0, i32 3
  %pos = load i64, ptr %offset, align 8
  %result = call { i64, %error } @gown.io.SectionReader.ReadAt(ptr %r, ptr %dst, i64 %pos)
  %count = extractvalue { i64, %error } %result, 0
  %next = add i64 %pos, %count
  store i64 %next, ptr %offset, align 8
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.io.SectionReader.Seek(ptr %r, i64 %delta, i64 %whence) {
  %offset = getelementptr %io.section, ptr %r, i32 0, i32 3
  %pos = load i64, ptr %offset, align 8
  %length = call i64 @gown.io.SectionReader.Size(ptr %r)
  %result = call { i64, %error } @gown.io.sectionSeek(i64 %pos, i64 %length, i64 %delta, i64 %whence)
  %next = extractvalue { i64, %error } %result, 0
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  %after = select i1 %ok, i64 %next, i64 %pos
  store i64 %after, ptr %offset, align 8
  ret { i64, %error } %result
}
