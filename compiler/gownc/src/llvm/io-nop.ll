; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style license.
; Adapted from go1.27.5 src/io/io.go and src/io/ioutil/ioutil.go.
; See src/slices/LICENSE and PATENTS.
;
; Store one pointer to the borrowed method table in the creating frame.
; A reader with WriteTo supplies both methods in lexical order.
%io.nop = type { ptr }

define internal %io.nop @gown.io.NopCloser(ptr %src) {
  %r = insertvalue %io.nop zeroinitializer, ptr %src, 0
  ret %io.nop %r
}

define internal %io.nop @gown.internal.nopWithWriterTo(ptr %src) {
  %r = call %io.nop @gown.io.NopCloser(ptr %src)
  ret %io.nop %r
}

define internal { i64, %error } @gown.io.nop.Read(ptr %r, ptr %dst) {
  %src = load ptr, ptr %r, align 8
  %object = load ptr, ptr %src, align 8
  %slot = getelementptr ptr, ptr %src, i64 1
  %read = load ptr, ptr %slot, align 8
  %pair = call { i64, %error } %read(ptr %object, ptr %dst)
  ret { i64, %error } %pair
}

define internal %error @gown.io.nop.Close(ptr %r) {
  ret %error zeroinitializer
}

define internal { i64, %error } @gown.io.nopWriter.Read(ptr %r, ptr %dst) {
  %pair = call { i64, %error } @gown.io.nop.Read(ptr %r, ptr %dst)
  ret { i64, %error } %pair
}

define internal %error @gown.io.nopWriter.Close(ptr %r) {
  ret %error zeroinitializer
}

define internal { i64, %error } @gown.io.nopWriter.WriteTo(ptr %r, ptr %dst) {
  %src = load ptr, ptr %r, align 8
  %object = load ptr, ptr %src, align 8
  %slot = getelementptr ptr, ptr %src, i64 2
  %write = load ptr, ptr %slot, align 8
  %pair = call { i64, %error } %write(ptr %object, ptr %dst)
  ret { i64, %error } %pair
}

define internal { i64, %error } @gown.internal.nopCopy(ptr %dst, ptr %src) {
  %pair = call { i64, %error } @gown.io.nopWriter.WriteTo(ptr %src, ptr %dst)
  ret { i64, %error } %pair
}
