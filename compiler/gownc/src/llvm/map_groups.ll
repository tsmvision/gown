; Copyright 2024 The Go Authors. All rights reserved.
; Copyright 2011 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Go 1.27.5 internal/runtime/maps group.go and map.go, hash/fnv/fnv.go.
; See scheduler/LICENSE and scheduler/PATENTS. Each allocation holds dense
; groups of eight slots. The descriptor counts entries and reserves groups.
; Keys are %buf values. Capacity -1 marks static bytes. -2 marks a scalar
; stored in the length word. -3 denotes a non-reflexive float.
declare i64 @llvm.cttz.i64(i64, i1 immarg)

define internal i64 @map.h2(%buf %key) {
entry:
  %tag = extractvalue %buf %key, 2
  %data = extractvalue %buf %key, 0
  %n = extractvalue %buf %key, 1
  %word = icmp slt i64 %tag, -1
  br i1 %word, label %finish, label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %byte ]
  %hash = phi i64 [ 14695981039346656037, %entry ], [ %updated, %byte ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %finish, label %byte
byte:
  %p = getelementptr i8, ptr %data, i64 %i
  %c = load i8, ptr %p
  %b = zext i8 %c to i64
  %mix = xor i64 %hash, %b
  %updated = mul i64 %mix, 1099511628211
  %next = add i64 %i, 1
  br label %test
finish:
  %result = phi i64 [ %n, %entry ], [ %hash, %test ]
  %lo = and i64 %result, 127
  %full = or i64 %lo, 128
  ret i64 %full
}

define internal ptr @map.control(ptr %base, i64 %i, i64 %stride) {
  %index = and i64 %i, -8
  %width = add i64 %stride, 1
  %offset = mul i64 %index, %width
  %ctrl = getelementptr i8, ptr %base, i64 %offset
  ret ptr %ctrl
}

define internal ptr @map.cell(ptr %base, i64 %i, i64 %stride) {
  %group = call ptr @map.control(ptr %base, i64 %i, i64 %stride)
  %slots = getelementptr i64, ptr %group, i64 1
  %lane = and i64 %i, 7
  %offset = mul i64 %lane, %stride
  %key = getelementptr i8, ptr %slots, i64 %offset
  ret ptr %key
}

; Port of ctrlGroupMatchH2. A borrow between bytes can set an extra
; candidate bit. Always compare the full key before returning an entry.
define internal i64 @map.match(i64 %ctrl, i64 %h2) {
  %repeat = mul i64 %h2, 72340172838076673
  %v = xor i64 %ctrl, %repeat
  %sub = sub i64 %v, 72340172838076673
  %inv = xor i64 %v, -1
  %both = and i64 %sub, %inv
  %matches = and i64 %both, 9259542123273814144
  ret i64 %matches
}

; Apply Go's getWithKeySmall to consecutive groups. There are no tombstones.
define internal i64 @map.find(ptr %owner, %buf %key, i64 %stride) {
entry:
  %needle = alloca %buf, align 8
  store %buf %key, ptr %needle, align 8
  %old = load %buf, ptr %owner, align 8
  %base = extractvalue %buf %old, 0
  %n = extractvalue %buf %old, 1
  %tag = extractvalue %buf %key, 2
  %word = icmp eq i64 %tag, -2
  %nan = icmp eq i64 %tag, -3
  %h2 = call i64 @map.h2(%buf %key)
  br i1 %nan, label %miss, label %test
test:
  %start = phi i64 [ 0, %entry ], [ %next, %scan ]
  %end = icmp uge i64 %start, %n
  br i1 %end, label %miss, label %group
group:
  %next = add i64 %start, 8
  %p = call ptr @map.control(ptr %base, i64 %start, i64 %stride)
  %ctrl = load i64, ptr %p, align 8
  %set = call i64 @map.match(i64 %ctrl, i64 %h2)
  br label %scan
scan:
  %bits = phi i64 [ %set, %group ], [ %rest, %compare ]
  %none = icmp eq i64 %bits, 0
  br i1 %none, label %test, label %first
first:
  %bit = call i64 @llvm.cttz.i64(i64 %bits, i1 true)
  %lane = lshr i64 %bit, 3
  %i = add i64 %start, %lane
  %valid = icmp ult i64 %i, %n
  br i1 %valid, label %check, label %miss
check:
  %slot = call ptr @map.cell(ptr %base, i64 %i, i64 %stride)
  br i1 %word, label %number, label %text
number:
  %stored = load %buf, ptr %slot, align 8
  %x = extractvalue %buf %stored, 1
  %y = extractvalue %buf %key, 1
  %same = icmp eq i64 %x, %y
  br label %compare
text:
  %equal = call i64 @gown.string.equal(ptr %slot, ptr %needle)
  %yes = icmp ne i64 %equal, 0
  br label %compare
compare:
  %match = phi i1 [ %same, %number ], [ %yes, %text ]
  %prev = sub i64 %bits, 1
  %rest = and i64 %bits, %prev
  br i1 %match, label %hit, label %scan
hit:
  ret i64 %i
miss:
  ret i64 -1
}

define internal void @map.release(%buf %key) {
  %tag = extractvalue %buf %key, 2
  %owned = icmp sge i64 %tag, 0
  br i1 %owned, label %free, label %done
free:
  call void @buf.drop(%buf %key)
  br label %done
done:
  ret void
}

define internal void @map.mark(ptr %base, i64 %i, i64 %stride, i64 %h) {
  %p = call ptr @map.control(ptr %base, i64 %i, i64 %stride)
  %ctrl = load i64, ptr %p, align 8
  %lane = and i64 %i, 7
  %shift = shl i64 %lane, 3
  %mask = shl i64 255, %shift
  %keep = xor i64 %mask, -1
  %cleared = and i64 %ctrl, %keep
  %bits = shl i64 %h, %shift
  %new = or i64 %cleared, %bits
  store i64 %new, ptr %p, align 8
  ret void
}

; Only change the old descriptor after growth succeeds. New values are
; zeroed before typed replacement, including the first slot of each group.
define internal ptr @map.put(ptr %owner, %buf %key, i64 %stride) {
entry:
  %i = call i64 @map.find(ptr %owner, %buf %key, i64 %stride)
  %old = load %buf, ptr %owner, align 8
  %data = extractvalue %buf %old, 0
  %n = extractvalue %buf %old, 1
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %insert, label %replace
replace:
  %prior = call ptr @map.cell(ptr %data, i64 %i, i64 %stride)
  %oldkey = load %buf, ptr %prior, align 8
  call void @map.release(%buf %oldkey)
  br label %commit
insert:
  %lane = and i64 %n, 7
  %first = icmp eq i64 %lane, 0
  br i1 %first, label %grow, label %init
grow:
  %used = lshr i64 %n, 3
  %groups = insertvalue %buf %old, i64 %used, 1
  %slots = mul i64 %stride, 8
  %size = add i64 %slots, 8
  %new = call %buf @owners.extend(%buf %groups, i64 %size)
  %base = extractvalue %buf %new, 0
  %ctrl = call ptr @map.control(ptr %base, i64 %n, i64 %stride)
  store i64 0, ptr %ctrl, align 8
  br label %init
init:
  %current = phi %buf [ %old, %insert ], [ %new, %grow ]
  %start = extractvalue %buf %current, 0
  %len = add i64 %n, 1
  %desc = insertvalue %buf %current, i64 %len, 1
  store %buf %desc, ptr %owner, align 8
  %added = call ptr @map.cell(ptr %start, i64 %n, i64 %stride)
  call void @llvm.memset.p0.i64(ptr %added, i8 0, i64 %stride, i1 false)
  %hash = call i64 @map.h2(%buf %key)
  call void @map.mark(ptr %start, i64 %n, i64 %stride, i64 %hash)
  br label %commit
commit:
  %slot = phi ptr [ %prior, %replace ], [ %added, %init ]
  store %buf %key, ptr %slot, align 8
  %dest = getelementptr %buf, ptr %slot, i64 1
  ret ptr %dest
}

; A miss resolves to a read-only zero value. The caller loads or drops
; the selected value before erasing the key. The last slot moves once.
define internal ptr @map.value(ptr %owner, i64 %i, i64 %stride, ptr %zero) {
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %miss, label %found
miss:
  ret ptr %zero
found:
  %base = load ptr, ptr %owner, align 8
  %cell = call ptr @map.cell(ptr %base, i64 %i, i64 %stride)
  %item = getelementptr %buf, ptr %cell, i64 1
  ret ptr %item
}

define internal void @map.erase(ptr %owner, i64 %i, i64 %stride) {
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %done, label %remove
remove:
  %old = load %buf, ptr %owner, align 8
  %base = extractvalue %buf %old, 0
  %n = extractvalue %buf %old, 1
  %last = sub i64 %n, 1
  %dest = call ptr @map.cell(ptr %base, i64 %i, i64 %stride)
  %key = load %buf, ptr %dest, align 8
  call void @map.release(%buf %key)
  %src = call ptr @map.cell(ptr %base, i64 %last, i64 %stride)
  %back = icmp eq i64 %i, %last
  br i1 %back, label %clear, label %fill
fill:
  %moved = load %buf, ptr %src, align 8
  %hash = call i64 @map.h2(%buf %moved)
  call void @map.mark(ptr %base, i64 %i, i64 %stride, i64 %hash)
  call void @llvm.memcpy.p0.p0.i64(ptr %dest, ptr %src, i64 %stride, i1 false)
  br label %clear
clear:
  call void @llvm.memset.p0.i64(ptr %src, i8 0, i64 %stride, i1 false)
  call void @map.mark(ptr %base, i64 %last, i64 %stride, i64 0)
  %new = insertvalue %buf %old, i64 %last, 1
  store %buf %new, ptr %owner, align 8
  br label %done
done:
  ret void
}
