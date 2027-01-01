; Copyright 2021 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Go 1.27.5 src/maps/maps.go. See scheduler/LICENSE and scheduler/PATENTS.
; Copy and Clone duplicate runtime keys. Only static bytes may be shared.
define internal %buf @gown.maps.Clone(ptr %src) {
  %dst = alloca %buf, align 8
  store %buf zeroinitializer, ptr %dst, align 8
  call void @gown.maps.Copy(ptr %dst, ptr %src)
  %out = load %buf, ptr %dst, align 8
  ret %buf %out
}

define internal void @gown.maps.Copy(ptr %dst, ptr %src) {
entry:
  %desc = load %buf, ptr %src, align 8
  %base = extractvalue %buf %desc, 0
  %n = extractvalue %buf %desc, 1
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %put ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %finish, label %read
read:
  %slot = call ptr @map.cell(ptr %base, i64 %i, i64 COUNT_STRIDE)
  %k = load %buf, ptr %slot, align 8
  %tag = extractvalue %buf %k, 2
  ; Static byte keys and inline integers have no allocation to duplicate.
  %inline = icmp slt i64 %tag, 0
  br i1 %inline, label %put, label %copy
copy:
  %own = call %buf @gown.internal.decodedText(ptr %slot)
  br label %put
put:
  %key = phi %buf [ %k, %read ], [ %own, %copy ]
  %q = getelementptr %buf, ptr %slot, i64 1
  %v = load i64, ptr %q, align 8
  %p = call ptr @map.put(ptr %dst, %buf %key, i64 COUNT_STRIDE)
  store i64 %v, ptr %p, align 8
  %next = add i64 %i, 1
  br label %test
finish:
  ret void
}

define internal PREDICATE_RESULT @map.same_value(i64 %x, i64 %y) {
  %eq = icmp eq i64 %x, %y
  ret i1 %eq
}

define internal i64 @gown.maps.Equal(ptr %lhs, ptr %rhs) {
  %result = call i64 @gown.maps.EqualFunc(ptr %lhs, ptr %rhs, ptr @map.same_value)
  ret i64 %result
}

define internal i64 @gown.maps.EqualFunc(ptr %lhs, ptr %rhs, ptr %equal) {
entry:
  %left = load %buf, ptr %lhs, align 8
  %right = load %buf, ptr %rhs, align 8
  %n = extractvalue %buf %left, 1
  %m = extractvalue %buf %right, 1
  %data = extractvalue %buf %left, 0
  %same = icmp eq i64 %n, %m
  br i1 %same, label %test, label %no
test:
  %i = phi i64 [ 0, %entry ], [ %next, %apply ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %yes, label %compare
compare:
  %p = call ptr @map.cell(ptr %data, i64 %i, i64 COUNT_STRIDE)
  %key = load %buf, ptr %p, align 8
  %index = call i64 @map.find(ptr %rhs, %buf %key, i64 COUNT_STRIDE)
  %present = icmp ne i64 %index, -1
  br i1 %present, label %apply, label %no
apply:
  %a = getelementptr %buf, ptr %p, i64 1
  %b = call ptr @map.value(ptr %rhs, i64 %index, i64 COUNT_STRIDE, ptr null)
  %x = load i64, ptr %a, align 8
  %y = load i64, ptr %b, align 8
  %match = call PREDICATE_RESULT %equal(i64 %x, i64 %y)
  %next = add i64 %i, 1
  br i1 %match, label %test, label %no
yes:
  ret i64 1
no:
  ret i64 0
}
