; Copyright 2024 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/map.go and src/internal/sync/hashtriemap.go.
; See scheduler/LICENSE and PATENTS. The last three words of a shared
; state hold the grouped map descriptor. Never lend a slot across a
; gate release. Range obtains an independent snapshot before calling out.
define internal void @sync.map.release(ptr %g) {
entry:
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %release
release:
  %old = atomicrmw sub ptr %g, i64 1 acq_rel
  %last = icmp eq i64 %old, 1
  br i1 %last, label %free, label %done
free:
  %desc = getelementptr i64, ptr %g, i64 2
  %map = load %buf, ptr %desc, align 8
  call void @map.drop.i64(%buf %map)
  %mem = insertvalue %buf zeroinitializer, ptr %g, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

; Operations return a copied value and a success flag. Match, update
; and deletion share one critical section even when many writers race.
define internal { i64, i64 } @sync.map.change(ptr %slot, i64 %word, i64 %old, i64 %new, i8 %op) {
entry:
  %initial = load ptr, ptr %slot, align 8
  %store = icmp eq i8 %op, 1
  %insertIfMissing = icmp eq i8 %op, 2
  %writes = or i1 %store, %insertIfMissing
  %present = icmp ne ptr %initial, null
  %access = or i1 %writes, %present
  br i1 %access, label %locked, label %empty
empty:
  ret { i64, i64 } zeroinitializer
locked:
  %g = call ptr @sync.ensure(ptr %slot)
  %desc = getelementptr i64, ptr %g, i64 2
  %raw = insertvalue %buf zeroinitializer, i64 %word, 1
  %key = insertvalue %buf %raw, i64 -2, 2
  call void @sync.gate(ptr %g)
  %i = call i64 @map.find(ptr %desc, %buf %key, i64 COUNT_STRIDE)
  %hit = icmp ne i64 %i, -1
  %found = zext i1 %hit to i64
  %cell = call ptr @map.value(ptr %desc, i64 %i, i64 COUNT_STRIDE, ptr @map.zero.i64)
  %prior = load i64, ptr %cell, align 8
  switch i8 %op, label %done [
    i8 1, label %write
    i8 2, label %insert
    i8 3, label %remove
    i8 4, label %compare
    i8 5, label %compare
  ]
compare:
  %equal = icmp eq i64 %old, %prior
  %matched = and i1 %hit, %equal
  br i1 %matched, label %commit, label %miss
commit:
  %swap = icmp eq i8 %op, 4
  br i1 %swap, label %write, label %remove
miss:
  br label %done
insert:
  br i1 %hit, label %done, label %write
write:
  %dst = call ptr @map.put(ptr %desc, %buf %key, i64 COUNT_STRIDE)
  store i64 %new, ptr %dst, align 8
  %ifAbsent = icmp eq i8 %op, 2
  %actual = select i1 %ifAbsent, i64 %new, i64 %prior
  br label %done
remove:
  call void @map.erase(ptr %desc, i64 %i, i64 COUNT_STRIDE)
  br label %done
done:
  %value = phi i64 [ %prior, %locked ], [ %prior, %insert ], [ %prior, %remove ], [ %actual, %write ], [ 0, %miss ]
  %flag = phi i64 [ %found, %locked ], [ %found, %insert ], [ %found, %remove ], [ %found, %write ], [ 0, %miss ]
  call void @sync.ungate(ptr %g)
  %out = insertvalue { i64, i64 } zeroinitializer, i64 %value, 0
  %result = insertvalue { i64, i64 } %out, i64 %flag, 1
  ret { i64, i64 } %result
}

define internal void @gown.sync.Map.Clear(ptr %slot) {
  %g = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %clear
clear:
  %desc = getelementptr i64, ptr %g, i64 2
  call void @sync.gate(ptr %g)
  %old = load %buf, ptr %desc, align 8
  store %buf zeroinitializer, ptr %desc, align 8
  call void @sync.ungate(ptr %g)
  call void @map.drop.i64(%buf %old)
  br label %done
done:
  ret void
}

define internal %buf @gown.sync.mapSnapshot(ptr %slot) {
  %g = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %miss, label %copy
miss:
  ret %buf zeroinitializer
copy:
  %desc = getelementptr i64, ptr %g, i64 2
  call void @sync.gate(ptr %g)
  %snapshot = call %buf @gown.maps.Clone(ptr %desc)
  call void @sync.ungate(ptr %g)
  ret %buf %snapshot
}

define internal { i64, i64 } @gown.sync.Map.Load(ptr %slot, i64 %key) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 0, i8 0)
  ret { i64, i64 } %out
}

define internal void @gown.sync.Map.Store(ptr %slot, i64 %key, i64 %value) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 %value, i8 1)
  ret void
}

define internal { i64, i64 } @gown.sync.Map.LoadOrStore(ptr %slot, i64 %key, i64 %value) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 %value, i8 2)
  ret { i64, i64 } %out
}

define internal { i64, i64 } @gown.sync.Map.Swap(ptr %slot, i64 %key, i64 %value) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 %value, i8 1)
  ret { i64, i64 } %out
}

define internal void @gown.sync.Map.Delete(ptr %slot, i64 %key) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 0, i8 3)
  ret void
}

define internal { i64, i64 } @gown.sync.Map.LoadAndDelete(ptr %slot, i64 %key) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 0, i64 0, i8 3)
  ret { i64, i64 } %out
}

define internal i64 @gown.sync.Map.CompareAndSwap(ptr %slot, i64 %key, i64 %old, i64 %value) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 %old, i64 %value, i8 4)
  %ok = extractvalue { i64, i64 } %out, 1
  ret i64 %ok
}

define internal i64 @gown.sync.Map.CompareAndDelete(ptr %slot, i64 %key, i64 %old) {
  %out = call { i64, i64 } @sync.map.change(ptr %slot, i64 %key, i64 %old, i64 0, i8 5)
  %ok = extractvalue { i64, i64 } %out, 1
  ret i64 %ok
}
