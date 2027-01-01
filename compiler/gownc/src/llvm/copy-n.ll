; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/io/io.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; ReaderFrom receives a temporary io.Reader with the limited source as its
; receiver. Both objects live until the synchronous ReadFrom returns.
define internal { i64, %error } @gown.bytes.copyN(ptr %dst, ptr %src, i64 %count) {
entry:
  %empty = icmp sle i64 %count, 0
  br i1 %empty, label %done, label %copy
done:
  ret { i64, %error } zeroinitializer
copy:
  %reader = alloca %io.reader, align 8
  %limited = call %io.reader @gown.io.LimitReader(ptr %src, i64 %count)
  store %io.reader %limited, ptr %reader, align 8
  %iface = alloca [2 x ptr], align 8
  store ptr %reader, ptr %iface, align 8
  %slot = getelementptr ptr, ptr %iface, i64 1
  store ptr @gown.io.streamReader.Read, ptr %slot, align 8
  %result = call { i64, %error } @gown.bytes.Buffer.ReadFrom(ptr %dst, ptr %iface)
  %written = extractvalue { i64, %error } %result, 0
  %cause = extractvalue { i64, %error } %result, 1
  %out = call { i64, %error } @gown.io.copyNResult(i64 %written, i64 %count, %error %cause)
  ret { i64, %error } %out
}
