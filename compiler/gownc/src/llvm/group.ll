; Copyright 2011 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/waitgroup.go. See
; compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
;
; The owner's private slot is initialized before a retained handle is
; published. The shared words are references, lock, manual count, managed
; count and current waiters. Only managed tickets complete during cleanup.
define internal ptr @group.ensure(ptr %slot) {
entry:
  %old = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %old, null
  br i1 %empty, label %create, label %present
create:
  %memory = call %buf @buf.make(i64 5, i64 5, i64 8)
  %new = extractvalue %buf %memory, 0
  store i64 1, ptr %new, align 8
  store ptr %new, ptr %slot, align 8
  ret ptr %new
present:
  ret ptr %old
}

define internal ptr @gown.sync.share(ptr %slot) {
  %g = call ptr @group.ensure(ptr %slot)
  %before = atomicrmw add ptr %g, i64 1 monotonic
  %valid = icmp ult i64 %before, 9223372036854775807
  call void @buf.check(i1 %valid)
  ret ptr %g
}

define internal void @group.lock(ptr %g) {
entry:
  %lock = getelementptr i64, ptr %g, i64 1
  br label %try
try:
  %pair = cmpxchg ptr %lock, i64 0, i64 1 acquire monotonic
  %ok = extractvalue { i64, i1 } %pair, 1
  br i1 %ok, label %held, label %retry
retry:
  call i32 @HOST_YIELD()
  br label %try
held:
  ret void
}

define internal void @group.unlock(ptr %g) {
  %lock = getelementptr i64, ptr %g, i64 1
  store atomic i64 0, ptr %lock release, align 8
  ret void
}

define internal i64 @group.count(ptr %g) {
  %manual = getelementptr i64, ptr %g, i64 2
  %managed = getelementptr i64, ptr %g, i64 3
  %a = load i64, ptr %manual, align 8
  %b = load i64, ptr %managed, align 8
  %n = add i64 %a, %b
  ret i64 %n
}

; Saturation is unnecessary here. Each counter starts in [0, 2^31),
; so any overflowing addition fails the unsigned range comparison.
define internal void @group.change(ptr %g, i64 %index, i64 %delta) {
  call void @group.lock(ptr %g)
  %count = call i64 @group.count(ptr %g)
  %part = getelementptr i64, ptr %g, i64 %index
  %old = load i64, ptr %part, align 8
  %next = add i64 %old, %delta
  %sum = add i64 %count, %delta
  %nonnegative = icmp ult i64 %next, 2147483648
  %fits = icmp ult i64 %sum, 2147483648
  %range = and i1 %nonnegative, %fits
  %waiters = getelementptr i64, ptr %g, i64 4
  %n = load i64, ptr %waiters, align 8
  %alone = icmp eq i64 %n, 0
  %active = icmp ne i64 %count, 0
  %same = icmp eq i64 %delta, 0
  %live = or i1 %active, %same
  %safe = or i1 %alone, %live
  %ok = and i1 %range, %safe
  call void @buf.check(i1 %ok)
  store i64 %next, ptr %part, align 8
  call void @group.unlock(ptr %g)
  ret void
}

define internal void @gown.sync.WaitGroup.Add(ptr %slot, i64 %delta) {
entry:
  %zero = icmp eq i64 %delta, 0
  br i1 %zero, label %done, label %add
add:
  %g = call ptr @group.ensure(ptr %slot)
  call void @group.change(ptr %g, i64 2, i64 %delta)
  br label %done
done:
  ret void
}

define internal void @gown.sync.WaitGroup.Done(ptr %slot) {
  call void @gown.sync.WaitGroup.Add(ptr %slot, i64 -1)
  ret void
}

define internal ptr @gown.sync.begin(ptr %slot) {
  %g = call ptr @gown.sync.share(ptr %slot)
  call void @group.change(ptr %g, i64 3, i64 1)
  ret ptr %g
}

; Retire the managed count and its reference before a waiting owner
; can observe completion. Serialize final releases with that transition.
define internal void @group.drop(ptr %g, i1 %ticket) {
entry:
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %lock
lock:
  call void @group.lock(ptr %g)
  br i1 %ticket, label %finish, label %release
finish:
  %managed = getelementptr i64, ptr %g, i64 3
  %n = load i64, ptr %managed, align 8
  %live = icmp ne i64 %n, 0
  call void @buf.check(i1 %live)
  %next = sub i64 %n, 1
  store i64 %next, ptr %managed, align 8
  br label %release
release:
  %before = atomicrmw sub ptr %g, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %free, label %unlock
unlock:
  call void @group.unlock(ptr %g)
  br label %done
free:
  %mem = insertvalue %buf zeroinitializer, ptr %g, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

define internal void @group.release(ptr %g) {
  call void @group.drop(ptr %g, i1 false)
  ret void
}

define internal void @group.finish(ptr %g) {
  call void @group.drop(ptr %g, i1 true)
  ret void
}

define internal void @gown.sync.WaitGroup.Wait(ptr %slot) {
entry:
  %g = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %check
check:
  call void @group.lock(ptr %g)
  %count = call i64 @group.count(ptr %g)
  %idle = icmp eq i64 %count, 0
  br i1 %idle, label %unlock, label %register
register:
  %waiters = getelementptr i64, ptr %g, i64 4
  %n = load i64, ptr %waiters, align 8
  %next = add i64 %n, 1
  store i64 %next, ptr %waiters, align 8
  br label %wait
wait:
  call void @group.unlock(ptr %g)
  call i32 @HOST_YIELD()
  call void @group.lock(ptr %g)
  %remaining = call i64 @group.count(ptr %g)
  %finished = icmp eq i64 %remaining, 0
  br i1 %finished, label %leave, label %wait
leave:
  %w = load i64, ptr %waiters, align 8
  %after = sub i64 %w, 1
  store i64 %after, ptr %waiters, align 8
  br label %unlock
unlock:
  call void @group.unlock(ptr %g)
  br label %done
done:
  ret void
}
