; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/bytes/buffer.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; The receiver owns the storage. Only its read-only view can escape a call.
define internal %buf @gown.bytes.Buffer.Bytes(ptr %owner) {
  %view = load %buf, ptr %owner, align 8
  ret %buf %view
}

define internal i64 @gown.bytes.Buffer.Len(ptr %owner) {
  %p = getelementptr %buf, ptr %owner, i32 0, i32 1
  %len = load i64, ptr %p, align 8
  ret i64 %len
}

define internal void @gown.bytes.Buffer.Truncate(ptr %owner, i64 %n) {
  %size = call i64 @gown.bytes.Buffer.Len(ptr %owner)
  %ok = icmp ule i64 %n, %size
  call void @buf.check(i1 %ok)
  %len = getelementptr %buf, ptr %owner, i32 0, i32 1
  store i64 %n, ptr %len, align 8
  ret void
}

define internal void @gown.bytes.Buffer.Reset(ptr %owner) {
  call void @gown.bytes.Buffer.Truncate(ptr %owner, i64 0)
  ret void
}

; Reserve the appended range once. Each descriptor is already bounded by
; MAX_CAP, so 2*cap+n fits in i64 even before the allocation limit check.
define internal ptr @bytes.grow(ptr %owner, i64 %n) {
entry:
  %old = load %buf, ptr %owner, align 8
  %data = extractvalue %buf %old, 0
  %len = extractvalue %buf %old, 1
  %cap = extractvalue %buf %old, 2
  %size = add i64 %len, %n
  %fits = icmp ule i64 %size, %cap
  br i1 %fits, label %finish, label %allocate
allocate:
  %twice = mul i64 %cap, 2
  %target = add i64 %twice, %n
  %small = icmp ult i64 %target, 64
  %newcap = select i1 %small, i64 64, i64 %target
  %valid = icmp ule i64 %newcap, 1152921504606846975
  call void @buf.check(i1 %valid)
  %new = call ptr @realloc(ptr %data, i64 %newcap)
  %alive = icmp ne ptr %new, null
  call void @buf.check(i1 %alive)
  br label %finish
finish:
  %base = phi ptr [ %data, %entry ], [ %new, %allocate ]
  %capacity = phi i64 [ %cap, %entry ], [ %newcap, %allocate ]
  %a = insertvalue %buf zeroinitializer, ptr %base, 0
  %b = insertvalue %buf %a, i64 %size, 1
  %c = insertvalue %buf %b, i64 %capacity, 2
  store %buf %c, ptr %owner, align 8
  %start = getelementptr i8, ptr %base, i64 %len
  ret ptr %start
}

define internal { i64, %error } @gown.bytes.Buffer.Write(ptr %owner, ptr %src) {
  %source = load %buf, ptr %src, align 8
  %data = extractvalue %buf %source, 0
  %n = extractvalue %buf %source, 1
  %start = call ptr @bytes.grow(ptr %owner, i64 %n)
  call void @llvm.memcpy.p0.p0.i64(ptr %start, ptr %data, i64 %n, i1 false)
  %result = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.bytes.Buffer.WriteString(ptr %owner, ptr %src) {
  %result = call { i64, %error } @gown.bytes.Buffer.Write(ptr %owner, ptr %src)
  ret { i64, %error } %result
}

define internal %error @gown.bytes.Buffer.WriteByte(ptr %owner, i64 %value) {
  %p = call ptr @bytes.grow(ptr %owner, i64 1)
  call void @buf.byte(ptr %p, i64 %value)
  ret %error zeroinitializer
}
