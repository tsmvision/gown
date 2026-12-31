; String data is UTF-8. Owned literals reserve one trailing zero outside len.
; The empty zero value has no allocation.
@.empty = private constant [1 x i8] zeroinitializer

define internal %buf @string.own(ptr %source, i64 %len) {
entry:
  %capacity = add i64 %len, 1
  %s = call %buf @buf.make(i64 %len, i64 %capacity, i64 1)
  %dst = extractvalue %buf %s, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %dst, ptr %source, i64 %len, i1 false)
  ret %buf %s
}

define internal ptr @string.data(ptr %s) {
entry:
  %base = load ptr, ptr %s, align 8
  %empty = icmp eq ptr %base, null
  %result = select i1 %empty, ptr @.empty, ptr %base
  ret ptr %result
}

; Copy an existing string or a byte buffer already checked for UTF-8 and NUL.
define internal %buf @gown.internal.decodedText(ptr %bytes) {
  %data = call ptr @string.data(ptr %bytes)
  %bufval = load %buf, ptr %bytes, align 8
  %len = extractvalue %buf %bufval, 1
  %result = call %buf @string.own(ptr %data, i64 %len)
  ret %buf %result
}

define internal i64 @gown.string.equal(ptr %lhs, ptr %rhs) {
entry:
  %a = load %buf, ptr %lhs, align 8
  %b = load %buf, ptr %rhs, align 8
  %x = extractvalue %buf %a, 0
  %y = extractvalue %buf %b, 0
  %n = extractvalue %buf %a, 1
  %m = extractvalue %buf %b, 1
  %same = icmp eq i64 %n, %m
  br i1 %same, label %test, label %no
test:
  %i = phi i64 [ 0, %entry ], [ %next, %compare ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %yes, label %compare
compare:
  %p = getelementptr i8, ptr %x, i64 %i
  %q = getelementptr i8, ptr %y, i64 %i
  %u = load i8, ptr %p, align 1
  %v = load i8, ptr %q, align 1
  %next = add i64 %i, 1
  %equal = icmp eq i8 %u, %v
  br i1 %equal, label %test, label %no
yes:
  ret i64 1
no:
  ret i64 0
}

; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/runtime/string.goc, concatstring and
; cmpstring. See upstream/go1.0.1/LICENSE and PATENTS.
define internal %buf @gown.string.concat(ptr %lhs, ptr %rhs) {
entry:
  %a = load %buf, ptr %lhs, align 8
  %b = load %buf, ptr %rhs, align 8
  %n = extractvalue %buf %a, 1
  %m = extractvalue %buf %b, 1
  %len = add i64 %n, %m
  %fits = icmp uge i64 %len, %n
  call void @buf.check(i1 %fits)
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %zero, label %copy
zero:
  ret %buf zeroinitializer
copy:
  ; Include a trailing zero outside the length. buf.make checks the
  ; allocation limit, including a capacity that wrapped back to zero.
  %cap = add i64 %len, 1
  %out = call %buf @buf.make(i64 %len, i64 %cap, i64 1)
  %start = extractvalue %buf %out, 0
  %tail = getelementptr i8, ptr %start, i64 %n
  %x = call ptr @string.data(ptr %lhs)
  %y = call ptr @string.data(ptr %rhs)
  call void @llvm.memcpy.p0.p0.i64(ptr %start, ptr %x, i64 %n, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %tail, ptr %y, i64 %m, i1 false)
  ret %buf %out
}

define internal i64 @gown.string.compare(ptr %lhs, ptr %rhs) {
entry:
  %a = load %buf, ptr %lhs, align 8
  %b = load %buf, ptr %rhs, align 8
  %n = extractvalue %buf %a, 1
  %m = extractvalue %buf %b, 1
  %x = extractvalue %buf %a, 0
  %y = extractvalue %buf %b, 0
  %shorter = icmp ult i64 %n, %m
  %bound = select i1 %shorter, i64 %n, i64 %m
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %check ]
  %done = icmp eq i64 %i, %bound
  br i1 %done, label %prefix, label %check
check:
  %p = getelementptr i8, ptr %x, i64 %i
  %q = getelementptr i8, ptr %y, i64 %i
  %left = load i8, ptr %p, align 1
  %right = load i8, ptr %q, align 1
  %same = icmp eq i8 %left, %right
  %next = add i64 %i, 1
  br i1 %same, label %test, label %unequal
unequal:
  %less = icmp ult i8 %left, %right
  %order = select i1 %less, i64 -1, i64 1
  ret i64 %order
prefix:
  %equal = icmp eq i64 %n, %m
  %longer = select i1 %equal, i64 0, i64 1
  %result = select i1 %shorter, i64 -1, i64 %longer
  ret i64 %result
}
