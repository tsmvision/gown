; Copyright 2009 The Go Authors. All rights reserved.
; Copyright 2021 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Port of nextslicecap in src/runtime/slice.go and the tail shift and
; clear in src/slices/slices.go (Go 1.27.5). See scheduler/LICENSE and
; scheduler/PATENTS. Only the initialized prefix owns its descriptors.
declare void @llvm.memmove.p0.p0.i64(ptr, ptr, i64, i1 immarg)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1 immarg)

define internal i64 @owners.next(i64 %needed, i64 %old) {
entry:
  %double = add i64 %old, %old
  %large = icmp sgt i64 %needed, %double
  br i1 %large, label %exact, label %check
check:
  %small = icmp slt i64 %old, 256
  br i1 %small, label %twice, label %loop
twice:
  ret i64 %double
loop:
  %cap = phi i64 [ %old, %check ], [ %next, %loop ]
  %adjusted = add i64 %cap, 768
  %step = ashr i64 %adjusted, 2
  %next = add i64 %cap, %step
  %enough = icmp uge i64 %next, %needed
  br i1 %enough, label %finish, label %loop
finish:
  %valid = icmp sgt i64 %next, 0
  br i1 %valid, label %smooth, label %exact
smooth:
  ret i64 %next
exact:
  ret i64 %needed
}

define internal void @owners.check(i64 %cap, i64 %stride) {
entry:
  %max = udiv i64 9223372036854775807, %stride
  %fits = icmp ule i64 %cap, %max
  call void @buf.check(i1 %fits)
  ret void
}

define internal %buf @owners.make(i64 %len, i64 %cap, i64 %stride) {
entry:
  call void @owners.check(i64 %cap, i64 %stride)
  %result = call %buf @buf.make(i64 %len, i64 %cap, i64 %stride)
  ret %buf %result
}

; Reallocation relocates each live element. Only the returned descriptor
; survives. No element destructor runs during this transfer.
define internal %buf @owners.extend(%buf %old, i64 %stride) {
entry:
  %data = extractvalue %buf %old, 0
  %len = extractvalue %buf %old, 1
  %cap = extractvalue %buf %old, 2
  %size = add i64 %len, 1
  %result = insertvalue %buf %old, i64 %size, 1
  %space = icmp ult i64 %len, %cap
  br i1 %space, label %reuse, label %grow
reuse:
  ret %buf %result
grow:
  %newcap = call i64 @owners.next(i64 %size, i64 %cap)
  call void @owners.check(i64 %newcap, i64 %stride)
  %bytes = mul i64 %newcap, %stride
  %new = call ptr @realloc(ptr %data, i64 %bytes)
  %ok = icmp ne ptr %new, null
  call void @buf.check(i1 %ok)
  %a = insertvalue %buf %result, ptr %new, 0
  %b = insertvalue %buf %a, i64 %newcap, 2
  ret %buf %b
}

; The caller has checked index and moved the selected value into SSA.
define internal void @owners.remove(ptr %owner, ptr %slot, i64 %index, i64 %stride) {
entry:
  %old = load %buf, ptr %owner, align 8
  %len = extractvalue %buf %old, 1
  %last = sub i64 %len, 1
  %tail = sub i64 %last, %index
  %size = mul i64 %tail, %stride
  %source = getelementptr i8, ptr %slot, i64 %stride
  call void @llvm.memmove.p0.p0.i64(ptr %slot, ptr %source, i64 %size, i1 false)
  %vacant = getelementptr i8, ptr %slot, i64 %size
  call void @llvm.memset.p0.i64(ptr %vacant, i8 0, i64 %stride, i1 false)
  %updated = insertvalue %buf %old, i64 %last, 1
  store %buf %updated, ptr %owner, align 8
  ret void
}

define internal %buf @owners.copy(%buf %src, i64 %width) {
entry:
  %count = extractvalue %buf %src, 1
  %dst = call %buf @buf.make(i64 %count, i64 %count, i64 %width)
  %data = extractvalue %buf %src, 0
  %copy = extractvalue %buf %dst, 0
  %bytes = mul i64 %count, %width
  call void @llvm.memcpy.p0.p0.i64(ptr %copy, ptr %data, i64 %bytes, i1 false)
  ret %buf %dst
}
