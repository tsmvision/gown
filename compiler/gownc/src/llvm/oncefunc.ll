; Copyright 2022 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/oncefunc.go. See the scheduler LICENSE
; and PATENTS. Every wrapper has a reference count, a destructor, the
; Once phase and a typed invocation entry. Its payload follows these words.
define internal ptr @once.function(ptr %slot) {
  %object = load ptr, ptr %slot, align 8
  %entry = getelementptr ptr, ptr %object, i64 3
  %invoke = load ptr, ptr %entry, align 8
  ret ptr %invoke
}

define internal void @once.release(ptr %object) {
entry:
  %empty = icmp eq ptr %object, null
  br i1 %empty, label %done, label %release
release:
  %before = atomicrmw sub ptr %object, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %drop, label %done
drop:
  ; Only an initializer that never started still owns its captures.
  %phase = getelementptr i64, ptr %object, i64 2
  %state = load atomic i64, ptr %phase acquire, align 8
  %fresh = icmp eq i64 %state, 0
  br i1 %fresh, label %unused, label %free
unused:
  %entryptr = getelementptr ptr, ptr %object, i64 1
  %destroy = load ptr, ptr %entryptr, align 8
  call void %destroy(ptr %object)
  br label %free
free:
  %mem = insertvalue %buf zeroinitializer, ptr %object, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}
