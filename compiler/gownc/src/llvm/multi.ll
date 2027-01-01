; Copyright 2010 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;

; Adapted from go1.27.5 src/io/multi.go and go1.0.1 src/pkg/io/multi.go.
; See library/slices and upstream/go1.0.1 for LICENSE and PATENTS.
; Endpoint pointers, count, current reader. Writers start at index zero
; on every call. Advance on EOF, retry immediately only for zero bytes.
%io.multi = type { ptr, i64, i64 }

define internal { i64, %error } @gown.io.multiReader.Read(ptr %r, ptr %dst) {
entry:
  %state = load %io.multi, ptr %r, align 8
  %streams = extractvalue %io.multi %state, 0
  %count = extractvalue %io.multi %state, 1
  %first = extractvalue %io.multi %state, 2
  %cursor = getelementptr %io.multi, ptr %r, i32 0, i32 2
  br label %loop
loop:
  %i = phi i64 [ %first, %entry ], [ %next, %advance ]
  %done = icmp eq i64 %i, %count
  br i1 %done, label %end, label %read
read:
  %slot = getelementptr ptr, ptr %streams, i64 %i
  %reader = load ptr, ptr %slot, align 8
  %next = add i64 %i, 1
  %last = icmp eq i64 %next, %count
  %last.arg = zext i1 %last to i64
  %result = call { i64, %error, i64 } @gown.io.multiRead(ptr %reader, ptr %dst, i64 %last.arg)
  %n = extractvalue { i64, %error, i64 } %result, 0
  %status = extractvalue { i64, %error, i64 } %result, 2
  %eof.seen = icmp ne i64 %status, 0
  br i1 %eof.seen, label %advance, label %finish
advance:
  store i64 %next, ptr %cursor, align 8
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %loop, label %finish
finish:
  %err = extractvalue { i64, %error, i64 } %result, 1
  %a = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  %pair = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %pair
end:
  %eof = call { i64, %error } @gown.io.multiEnd()
  ret { i64, %error } %eof
}

define internal { i64, %error } @gown.io.multiWriter.Write(ptr %w, ptr %src) {
entry:
  %state = load %io.multi, ptr %w, align 8
  %streams = extractvalue %io.multi %state, 0
  %count = extractvalue %io.multi %state, 1
  br label %loop
loop:
  %i = phi i64 [ 0, %entry ], [ %next, %write ]
  %done = icmp eq i64 %i, %count
  br i1 %done, label %finish, label %write
write:
  %slot = getelementptr ptr, ptr %streams, i64 %i
  %writer = load ptr, ptr %slot, align 8
  %result = call { i64, %error } @gown.io.multiWrite(ptr %writer, ptr %src)
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  %next = add i64 %i, 1
  br i1 %ok, label %loop, label %error_exit
error_exit:
  ret { i64, %error } %result
finish:
  %size = getelementptr %buf, ptr %src, i32 0, i32 1
  %length = load i64, ptr %size, align 8
  %out = insertvalue { i64, %error } zeroinitializer, i64 %length, 0
  ret { i64, %error } %out
}
