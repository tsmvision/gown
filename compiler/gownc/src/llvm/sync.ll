; Shared by a WaitGroup, Mutex, RWMutex or Once. The parent initializes the
; slot before publishing a handle. References and a short metadata lock
; precede three private state words. A user lock never holds this gate
; during user code or while parking a worker.
define internal ptr @sync.ensure(ptr %slot) {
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
  %g = call ptr @sync.ensure(ptr %slot)
  %before = atomicrmw add ptr %g, i64 1 monotonic
  %valid = icmp ult i64 %before, 9223372036854775807
  call void @buf.check(i1 %valid)
  ret ptr %g
}

define internal void @sync.gate(ptr %g) {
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

define internal void @sync.ungate(ptr %g) {
  %lock = getelementptr i64, ptr %g, i64 1
  store atomic i64 0, ptr %lock release, align 8
  ret void
}

define internal void @sync.dropLocked(ptr %g) {
entry:
  %before = atomicrmw sub ptr %g, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %free, label %unlock
unlock:
  call void @sync.ungate(ptr %g)
  br label %done
free:
  %mem = insertvalue %buf zeroinitializer, ptr %g, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

define internal void @sync.release(ptr %g) {
entry:
  %empty = icmp eq ptr %g, null
  br i1 %empty, label %done, label %drop
drop:
  call void @sync.gate(ptr %g)
  call void @sync.dropLocked(ptr %g)
  br label %done
done:
  ret void
}
