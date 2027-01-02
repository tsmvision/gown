; Copyright 2022 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/atomic/type.go and doc.go.
; See scheduler/LICENSE and scheduler/PATENTS.
; Word two holds a retained Int64 state, never a caller's stack address.
; The gate covers the read-to-retain window. Exchange transfers the old
; reference to the caller. Release displaced targets after leaving the gate.

define internal void @atomic.pointer.release(ptr %state) {
entry:
  %empty = icmp eq ptr %state, null
  br i1 %empty, label %done, label %release
release:
  %before = atomicrmw sub ptr %state, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %drain, label %done
drain:
  %field = getelementptr i64, ptr %state, i64 2
  %target = load atomic ptr, ptr %field seq_cst, align 8
  call void @sync.release(ptr %target)
  %mem = insertvalue %buf zeroinitializer, ptr %state, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

define internal ptr @atomic.target.retain(ptr %slot) {
entry:
  %nil = icmp eq ptr %slot, null
  br i1 %nil, label %empty, label %share
empty:
  ret ptr null
share:
  %state = call ptr @gown.sync.share(ptr %slot)
  ret ptr %state
}

define internal { ptr, i64 } @atomic.target.result(ptr %handle) {
  %present = icmp ne ptr %handle, null
  %flag = zext i1 %present to i64
  %out = insertvalue { ptr, i64 } zeroinitializer, ptr %handle, 0
  %result = insertvalue { ptr, i64 } %out, i64 %flag, 1
  ret { ptr, i64 } %result
}

define internal { ptr, i64 } @gown.atomic.Pointer.Load(ptr %slot) {
entry:
  %state = load ptr, ptr %slot, align 8
  %zero = icmp eq ptr %state, null
  br i1 %zero, label %empty, label %read
read:
  call void @sync.gate(ptr %state)
  %field = getelementptr i64, ptr %state, i64 2
  %target = load atomic ptr, ptr %field seq_cst, align 8
  %absent = icmp eq ptr %target, null
  br i1 %absent, label %unlock, label %retain
retain:
  %held = call ptr @gown.sync.share(ptr %field)
  br label %unlock
unlock:
  call void @sync.ungate(ptr %state)
  %pair = call { ptr, i64 } @atomic.target.result(ptr %target)
  ret { ptr, i64 } %pair
empty:
  ret { ptr, i64 } zeroinitializer
}

define internal { ptr, i64 } @gown.atomic.Pointer.Swap(ptr %slot, ptr %new) {
  %state = call ptr @sync.ensure(ptr %slot)
  %next = call ptr @atomic.target.retain(ptr %new)
  call void @sync.gate(ptr %state)
  %field = getelementptr i64, ptr %state, i64 2
  %old = atomicrmw xchg ptr %field, ptr %next seq_cst, align 8
  call void @sync.ungate(ptr %state)
  %pair = call { ptr, i64 } @atomic.target.result(ptr %old)
  ret { ptr, i64 } %pair
}

define internal void @gown.atomic.Pointer.Store(ptr %slot, ptr %new) {
  %swapped = call { ptr, i64 } @gown.atomic.Pointer.Swap(ptr %slot, ptr %new)
  %old = extractvalue { ptr, i64 } %swapped, 0
  call void @sync.release(ptr %old)
  ret void
}

define internal i64 @gown.atomic.Pointer.CompareAndSwap(ptr %slot, ptr %old, ptr %new) {
entry:
  ; A distinct zero-initialized Int64 without heap state cannot be installed.
  ; Only the literal nil matches an empty pointer.
  %nil = icmp eq ptr %old, null
  br i1 %nil, label %check, label %look
look:
  %handle = load ptr, ptr %old, align 8
  %fresh = icmp eq ptr %handle, null
  br i1 %fresh, label %miss, label %check
miss:
  ret i64 0
check:
  %expected = phi ptr [ null, %entry ], [ %handle, %look ]
  %state = call ptr @sync.ensure(ptr %slot)
  %next = call ptr @atomic.target.retain(ptr %new)
  call void @sync.gate(ptr %state)
  %field = getelementptr i64, ptr %state, i64 2
  %pair = cmpxchg ptr %field, ptr %expected, ptr %next seq_cst seq_cst
  %ok = extractvalue { ptr, i1 } %pair, 1
  call void @sync.ungate(ptr %state)
  %unused = select i1 %ok, ptr %expected, ptr %next
  call void @sync.release(ptr %unused)
  %result = zext i1 %ok to i64
  ret i64 %result
}

define internal { ptr, i64 } @gown.atomic.LoadPointer(ptr %slot) {
  %v = call { ptr, i64 } @gown.atomic.Pointer.Load(ptr %slot)
  ret { ptr, i64 } %v
}

define internal void @gown.atomic.StorePointer(ptr %slot, ptr %new) {
  call void @gown.atomic.Pointer.Store(ptr %slot, ptr %new)
  ret void
}

define internal { ptr, i64 } @gown.atomic.SwapPointer(ptr %slot, ptr %new) {
  %v = call { ptr, i64 } @gown.atomic.Pointer.Swap(ptr %slot, ptr %new)
  ret { ptr, i64 } %v
}

define internal i64 @gown.atomic.CompareAndSwapPointer(ptr %slot, ptr %old, ptr %new) {
  %ok = call i64 @gown.atomic.Pointer.CompareAndSwap(ptr %slot, ptr %old, ptr %new)
  ret i64 %ok
}
