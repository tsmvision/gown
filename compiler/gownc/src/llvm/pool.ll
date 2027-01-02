; Copyright 2013 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/pool.go. See scheduler/LICENSE and PATENTS.
; Private state after the reference count and gate is a table, its depth,
; and a static factory. Cache at most 64 owned descriptors per shared pool.
define internal void @gown.sync.poolSet(ptr %slot, ptr %new) {
  %g = call ptr @sync.ensure(ptr %slot)
  %factory = getelementptr ptr, ptr %g, i64 4
  call void @sync.gate(ptr %g)
  store ptr %new, ptr %factory, align 8
  call void @sync.ungate(ptr %g)
  ret void
}

define internal void @gown.sync.poolClear(ptr %slot) {
  call void @gown.sync.poolSet(ptr %slot, ptr null)
  ret void
}

define internal void @gown.sync.Pool.Put(ptr %slot, %buf %item) {
entry:
  %p = extractvalue %buf %item, 0
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %done, label %lock
lock:
  %g = call ptr @sync.ensure(ptr %slot)
  %table = getelementptr ptr, ptr %g, i64 2
  %depth = getelementptr i64, ptr %g, i64 3
  call void @sync.gate(ptr %g)
  %n = load i64, ptr %depth, align 8
  %full = icmp eq i64 %n, 64
  br i1 %full, label %discard, label %ensure
discard:
  call void @sync.ungate(ptr %g)
  call void @buf.drop(%buf %item)
  br label %done
ensure:
  %current = load ptr, ptr %table, align 8
  %missing = icmp eq ptr %current, null
  br i1 %missing, label %allocate, label %push
allocate:
  %mem = call %buf @buf.make(i64 64, i64 64, i64 ptrtoint (ptr getelementptr (%buf, ptr null, i64 1) to i64))
  %data = extractvalue %buf %mem, 0
  store ptr %data, ptr %table, align 8
  br label %push
push:
  %base = phi ptr [ %current, %ensure ], [ %data, %allocate ]
  %cell = getelementptr %buf, ptr %base, i64 %n
  store %buf %item, ptr %cell, align 8
  %next = add nuw i64 %n, 1
  store i64 %next, ptr %depth, align 8
  call void @sync.ungate(ptr %g)
  br label %done
done:
  ret void
}

; A direct New call bypasses cached entries and requires a factory.
; A Get may yield an empty buffer. Never call user code under the gate.
define internal %buf @sync.pool.get(ptr %slot, i1 %direct) {
entry:
  %g = load ptr, ptr %slot, align 8
  %zero = icmp eq ptr %g, null
  br i1 %zero, label %empty, label %lock
lock:
  %table = getelementptr ptr, ptr %g, i64 2
  %depth = getelementptr i64, ptr %g, i64 3
  %factory = getelementptr ptr, ptr %g, i64 4
  call void @sync.gate(ptr %g)
  %n = load i64, ptr %depth, align 8
  %none = icmp eq i64 %n, 0
  %useNew = or i1 %none, %direct
  br i1 %useNew, label %lookup, label %pop
pop:
  %i = sub nuw i64 %n, 1
  %base = load ptr, ptr %table, align 8
  %cell = getelementptr %buf, ptr %base, i64 %i
  %item = load %buf, ptr %cell, align 8
  store %buf zeroinitializer, ptr %cell, align 8
  store i64 %i, ptr %depth, align 8
  call void @sync.ungate(ptr %g)
  ret %buf %item
lookup:
  %fn = load ptr, ptr %factory, align 8
  call void @sync.ungate(ptr %g)
  %missing = icmp eq ptr %fn, null
  br i1 %missing, label %empty, label %call
call:
  %new = call %buf %fn()
  ret %buf %new
empty:
  %allowed = xor i1 %direct, true
  call void @buf.check(i1 %allowed)
  ret %buf zeroinitializer
}

define internal %buf @gown.sync.Pool.Get(ptr %slot) {
  %v = call %buf @sync.pool.get(ptr %slot, i1 false)
  ret %buf %v
}

define internal %buf @gown.sync.Pool.New(ptr %slot) {
  %v = call %buf @sync.pool.get(ptr %slot, i1 true)
  ret %buf %v
}

define internal void @sync.pool.release(ptr %g) {
entry:
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %release
release:
  %old = atomicrmw sub ptr %g, i64 1 acq_rel
  %last = icmp eq i64 %old, 1
  br i1 %last, label %drain, label %done
drain:
  %table = getelementptr ptr, ptr %g, i64 2
  %depth = getelementptr i64, ptr %g, i64 3
  %base = load ptr, ptr %table, align 8
  %n = load i64, ptr %depth, align 8
  br label %loop
loop:
  %i = phi i64 [ 0, %drain ], [ %next, %item ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %free, label %item
item:
  %cell = getelementptr %buf, ptr %base, i64 %i
  %v = load %buf, ptr %cell, align 8
  call void @buf.drop(%buf %v)
  %next = add nuw i64 %i, 1
  br label %loop
free:
  %cells = insertvalue %buf zeroinitializer, ptr %base, 0
  call void @buf.drop(%buf %cells)
  %mem = insertvalue %buf zeroinitializer, ptr %g, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}
