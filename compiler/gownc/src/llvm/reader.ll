; Copyright 2009 The Go Authors. All rights reserved.
; Copyright 2012 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/bytes/reader.go and src/pkg/strings/reader.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; The input descriptor is borrowed. Only the cursor and previous rune move.
define internal %cursor @gown.PKG.NewReader(ptr %src) {
  %view = load %buf, ptr %src, align 8
  %a = insertvalue %cursor zeroinitializer, %buf %view, 0
  %reader = insertvalue %cursor %a, i64 -1, 2
  ret %cursor %reader
}

define internal i64 @gown.PKG.Reader.Len(ptr %r) {
  %state = load %cursor, ptr %r, align 8
  %size = extractvalue %cursor %state, 0, 1
  %pos = extractvalue %cursor %state, 1
  %remaining = sub i64 %size, %pos
  %past = icmp ult i64 %size, %pos
  %n = select i1 %past, i64 0, i64 %remaining
  ret i64 %n
}

define internal void @PKG.advance(ptr %r, i64 %pos, i64 %prev) {
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  %previous = getelementptr %cursor, ptr %r, i32 0, i32 2
  store i64 %pos, ptr %offset, align 8
  store i64 %prev, ptr %previous, align 8
  ret void
}

define internal { i64, %error } @gown.PKG.Reader.Read(ptr %r, ptr %dst) {
entry:
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  %pos = load i64, ptr %offset, align 8
  %result = call { i64, %error } @gown.PKG.readerRead(ptr %r, ptr %dst, i64 %pos, i64 0, i64 IS_TEXT)
  %n = extractvalue { i64, %error } %result, 0
  %got = icmp ne i64 %n, 0
  br i1 %got, label %advance, label %finish
advance:
  %next = add i64 %pos, %n
  call void @PKG.advance(ptr %r, i64 %next, i64 -1)
  br label %finish
finish:
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.PKG.Reader.ReadAt(ptr %r, ptr %dst, i64 %off) {
  %result = call { i64, %error } @gown.PKG.readerRead(ptr %r, ptr %dst, i64 %off, i64 1, i64 IS_TEXT)
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.PKG.Reader.ReadByte(ptr %r) {
entry:
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  %pos = load i64, ptr %offset, align 8
  %result = call { i64, %error } @gown.PKG.readerByte(ptr %r, i64 %pos)
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  br i1 %ok, label %advance, label %finish
advance:
  %next = add i64 %pos, 1
  call void @PKG.advance(ptr %r, i64 %next, i64 -1)
  br label %finish
finish:
  ret { i64, %error } %result
}

define internal %error @gown.PKG.Reader.UnreadByte(ptr %r) {
entry:
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  %pos = load i64, ptr %offset, align 8
  %ok = icmp sgt i64 %pos, 0
  br i1 %ok, label %rewind, label %fail
rewind:
  %next = sub i64 %pos, 1
  call void @PKG.advance(ptr %r, i64 %next, i64 -1)
  ret %error zeroinitializer
fail:
  %err = call %error @gown.PKG.readerStart(i64 IS_TEXT)
  ret %error %err
}

define internal { i64, i64, %error } @gown.PKG.Reader.ReadRune(ptr %r) {
entry:
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  %pos = load i64, ptr %offset, align 8
  %result = call { i64, i64, %error } @gown.PKG.readerRune(ptr %r, i64 %pos)
  %n = extractvalue { i64, i64, %error } %result, 1
  %got = icmp ne i64 %n, 0
  br i1 %got, label %advance, label %finish
advance:
  %next = add i64 %pos, %n
  call void @PKG.advance(ptr %r, i64 %next, i64 %pos)
  br label %finish
finish:
  ret { i64, i64, %error } %result
}

define internal %error @gown.PKG.Reader.UnreadRune(ptr %r) {
entry:
  %previous = getelementptr %cursor, ptr %r, i32 0, i32 2
  %prev = load i64, ptr %previous, align 8
  %ok = icmp sge i64 %prev, 0
  br i1 %ok, label %rewind, label %fail
rewind:
  call void @PKG.advance(ptr %r, i64 %prev, i64 -1)
  ret %error zeroinitializer
fail:
  %err = call %error @gown.PKG.readerLast(i64 IS_TEXT)
  ret %error %err
}

define internal { i64, %error } @gown.PKG.Reader.Seek(ptr %r, i64 %off, i64 %whence) {
entry:
  %state = load %cursor, ptr %r, align 8
  %size = extractvalue %cursor %state, 0, 1
  %pos = extractvalue %cursor %state, 1
  %result = call { i64, %error } @gown.PKG.readerSeek(i64 %pos, i64 %size, i64 %off, i64 %whence, i64 IS_TEXT)
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  br i1 %ok, label %set, label %finish
set:
  %next = extractvalue { i64, %error } %result, 0
  %offset = getelementptr %cursor, ptr %r, i32 0, i32 1
  store i64 %next, ptr %offset, align 8
  br label %finish
finish:
  ret { i64, %error } %result
}
