; Copyright 2011 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/cond.go and the notifyList operations
; in src/runtime/sema.go. See scheduler/LICENSE and PATENTS.
;
; A condition owns a retained lock, not its caller's slot. The header
; words are [refs, gate, issued, notified, lock, read mode].
define internal ptr @cond.make(ptr %lock, i64 %read) {
  %state = call ptr @gown.sync.share(ptr %lock)
  %mem = call %buf @buf.make(i64 6, i64 6, i64 8)
  %c = extractvalue %buf %mem, 0
  store i64 1, ptr %c, align 8
  %l = getelementptr i64, ptr %c, i64 4
  store ptr %state, ptr %l, align 8
  %mode = getelementptr i64, ptr %c, i64 5
  store i64 %read, ptr %mode, align 8
  ret ptr %c
}

define internal ptr @gown.sync.NewCond(ptr %slot) {
  %c = call ptr @cond.make(ptr %slot, i64 0)
  ret ptr %c
}

define internal ptr @gown.sync.newReadCond(ptr %slot) {
  %c = call ptr @cond.make(ptr %slot, i64 1)
  ret ptr %c
}

define internal ptr @gown.sync.newLinkedCond(ptr %slot) {
  %old = load ptr, ptr %slot, align 8
  %l = getelementptr i64, ptr %old, i64 4
  %mode = getelementptr i64, ptr %old, i64 5
  %read = load i64, ptr %mode, align 8
  %c = call ptr @cond.make(ptr %l, i64 %read)
  ret ptr %c
}

define internal void @cond.release(ptr %c) {
entry:
  %empty = icmp eq ptr %c, null
  br i1 %empty, label %done, label %release
release:
  %before = atomicrmw sub ptr %c, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %free, label %done
free:
  %l = getelementptr i64, ptr %c, i64 4
  %lock = load ptr, ptr %l, align 8
  call void @sync.release(ptr %lock)
  %mem = insertvalue %buf zeroinitializer, ptr %c, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

define internal void @gown.sync.condLocker.Lock(ptr %slot) {
  %c = load ptr, ptr %slot, align 8
  %l = getelementptr i64, ptr %c, i64 4
  %mode = getelementptr i64, ptr %c, i64 5
  %value = load i64, ptr %mode, align 8
  %read = icmp ne i64 %value, 0
  call i64 @mutex.take(ptr %l, i1 %read, i1 false)
  ret void
}

define internal void @gown.sync.condLocker.Unlock(ptr %slot) {
  %c = load ptr, ptr %slot, align 8
  %l = getelementptr i64, ptr %c, i64 4
  %mode = getelementptr i64, ptr %c, i64 5
  %value = load i64, ptr %mode, align 8
  %read = icmp ne i64 %value, 0
  call void @mutex.give(ptr %l, i1 %read)
  ret void
}

define internal void @gown.sync.Cond.Wait(ptr %slot) {
entry:
  %c = load ptr, ptr %slot, align 8
  %issued = getelementptr i64, ptr %c, i64 2
  %notified = getelementptr i64, ptr %c, i64 3
  ; Reserve before unlock, including when several RLock holders wait.
  call void @sync.gate(ptr %c)
  %ticket = load i64, ptr %issued, align 8
  %next = add i64 %ticket, 1
  store i64 %next, ptr %issued, align 8
  call void @sync.ungate(ptr %c)
  call void @gown.sync.condLocker.Unlock(ptr %slot)
  br label %wait
wait:
  call void @sync.gate(ptr %c)
  %limit = load i64, ptr %notified, align 8
  call void @sync.ungate(ptr %c)
  ; A signed difference preserves ticket order across counter wrap.
  %distance = sub i64 %limit, %ticket
  %awake = icmp sgt i64 %distance, 0
  br i1 %awake, label %resume, label %park
park:
  call i32 @HOST_YIELD()
  br label %wait
resume:
  call void @gown.sync.condLocker.Lock(ptr %slot)
  ret void
}

define internal void @cond.notify(ptr %slot, i1 %all) {
  %c = load ptr, ptr %slot, align 8
  %issued = getelementptr i64, ptr %c, i64 2
  %notified = getelementptr i64, ptr %c, i64 3
  call void @sync.gate(ptr %c)
  %tail = load i64, ptr %issued, align 8
  %head = load i64, ptr %notified, align 8
  %empty = icmp eq i64 %head, %tail
  %limit = or i1 %empty, %all
  %next = add i64 %head, 1
  %end = select i1 %limit, i64 %tail, i64 %next
  store i64 %end, ptr %notified, align 8
  call void @sync.ungate(ptr %c)
  ret void
}

define internal void @gown.sync.Cond.Signal(ptr %slot) {
  call void @cond.notify(ptr %slot, i1 false)
  ret void
}

define internal void @gown.sync.Cond.Broadcast(ptr %slot) {
  call void @cond.notify(ptr %slot, i1 true)
  ret void
}
