; Copyright 2009 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/mutex.go, src/internal/sync/mutex.go
; and src/sync/rwmutex.go. See compiler/gownc/src/llvm/scheduler/LICENSE
; and PATENTS.
;
; State words after the reference count and the metadata gate are
; [next writer ticket, serving ticket, readers or -1 for a writer].
; A writer claims a ticket before parking. Incoming readers wait while
; any ticket is outstanding. Read lockers retain the same state.
define internal i64 @mutex.take(ptr %slot, i1 %read, i1 %try) {
entry:
  %g = call ptr @sync.ensure(ptr %slot)
  %next = getelementptr i64, ptr %g, i64 2
  %serving = getelementptr i64, ptr %g, i64 3
  %holders = getelementptr i64, ptr %g, i64 4
  br i1 %try, label %attempt, label %enter
attempt:
  %gate = getelementptr i64, ptr %g, i64 1
  %pair = cmpxchg ptr %gate, i64 0, i64 1 acquire monotonic
  %won = extractvalue { i64, i1 } %pair, 1
  br i1 %won, label %issue, label %fail
enter:
  call void @sync.gate(ptr %g)
  br label %issue
issue:
  %ticket = load i64, ptr %next, align 8
  %following = add i64 %ticket, 1
  %skip = or i1 %read, %try
  br i1 %skip, label %check, label %enqueue
enqueue:
  store i64 %following, ptr %next, align 8
  br label %check
check:
  %head = load i64, ptr %serving, align 8
  %tail = load i64, ptr %next, align 8
  %count = load i64, ptr %holders, align 8
  %noWriters = icmp eq i64 %head, %tail
  %myTurn = icmp eq i64 %head, %ticket
  %free = icmp eq i64 %count, 0
  %exclusive = and i1 %free, %myTurn
  %ok = select i1 %read, i1 %noWriters, i1 %exclusive
  br i1 %ok, label %take, label %busy
busy:
  call void @sync.ungate(ptr %g)
  br i1 %try, label %fail, label %park
fail:
  ret i64 0
park:
  call i32 @HOST_YIELD()
  call void @sync.gate(ptr %g)
  br label %check
take:
  br i1 %read, label %reader, label %writer
reader:
  %room = icmp ult i64 %count, 1073741823
  call void @buf.check(i1 %room)
  %increment = add i64 %count, 1
  store i64 %increment, ptr %holders, align 8
  br label %done
writer:
  ; A successful TryLock reserves its ticket only now. A blocking
  ; writer leaves newer requests untouched.
  %issued = select i1 %try, i64 %following, i64 %tail
  store i64 %issued, ptr %next, align 8
  store i64 -1, ptr %holders, align 8
  br label %done
done:
  call void @sync.ungate(ptr %g)
  ret i64 1
}

define internal void @mutex.give(ptr %slot, i1 %read) {
entry:
  %g = load ptr, ptr %slot, align 8
  %live = icmp ne ptr %g, null
  call void @buf.check(i1 %live)
  call void @sync.gate(ptr %g)
  %holders = getelementptr i64, ptr %g, i64 4
  %count = load i64, ptr %holders, align 8
  br i1 %read, label %reader, label %writer
reader:
  %positive = icmp sgt i64 %count, 0
  call void @buf.check(i1 %positive)
  %less = sub i64 %count, 1
  store i64 %less, ptr %holders, align 8
  br label %done
writer:
  %held = icmp eq i64 %count, -1
  call void @buf.check(i1 %held)
  %serving = getelementptr i64, ptr %g, i64 3
  %ticket = load i64, ptr %serving, align 8
  %next = add i64 %ticket, 1
  store i64 %next, ptr %serving, align 8
  store i64 0, ptr %holders, align 8
  br label %done
done:
  call void @sync.ungate(ptr %g)
  ret void
}

define internal ptr @gown.sync.RWMutex.RLocker(ptr %slot) {
  %view = call ptr @gown.sync.share(ptr %slot)
  ret ptr %view
}

define internal void @gown.sync.Mutex.Lock(ptr %slot) {
  call i64 @mutex.take(ptr %slot, i1 false, i1 false)
  ret void
}

define internal void @gown.sync.Mutex.Unlock(ptr %slot) {
  call void @mutex.give(ptr %slot, i1 false)
  ret void
}

define internal i64 @gown.sync.Mutex.TryLock(ptr %slot) {
  %ok = call i64 @mutex.take(ptr %slot, i1 false, i1 true)
  ret i64 %ok
}

define internal void @gown.sync.RWMutex.Lock(ptr %slot) {
  call i64 @mutex.take(ptr %slot, i1 false, i1 false)
  ret void
}

define internal void @gown.sync.RWMutex.Unlock(ptr %slot) {
  call void @mutex.give(ptr %slot, i1 false)
  ret void
}

define internal i64 @gown.sync.RWMutex.TryLock(ptr %slot) {
  %ok = call i64 @mutex.take(ptr %slot, i1 false, i1 true)
  ret i64 %ok
}

define internal void @gown.sync.RWMutex.RLock(ptr %slot) {
  call i64 @mutex.take(ptr %slot, i1 true, i1 false)
  ret void
}

define internal void @gown.sync.RWMutex.RUnlock(ptr %slot) {
  call void @mutex.give(ptr %slot, i1 true)
  ret void
}

define internal i64 @gown.sync.RWMutex.TryRLock(ptr %slot) {
  %ok = call i64 @mutex.take(ptr %slot, i1 true, i1 true)
  ret i64 %ok
}

define internal void @gown.sync.rlocker.Lock(ptr %slot) {
  call i64 @mutex.take(ptr %slot, i1 true, i1 false)
  ret void
}

define internal void @gown.sync.rlocker.Unlock(ptr %slot) {
  call void @mutex.give(ptr %slot, i1 true)
  ret void
}
