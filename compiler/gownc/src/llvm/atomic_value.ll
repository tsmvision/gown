; Copyright 2014 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/atomic/value.go. See scheduler/LICENSE
; and scheduler/PATENTS. Keep the first-store marker separate from every
; possible signed payload. The first writer publishes a complete word
; before changing the marker from initializing (1) to present (2).
define internal i1 @atomic.publish(ptr %state, i64 %new) {
entry:
  %status = getelementptr i64, ptr %state, i64 2
  %data = getelementptr i64, ptr %state, i64 3
  br label %check
check:
  %stage = load atomic i64, ptr %status seq_cst, align 8
  switch i64 %stage, label %check [ i64 0, label %claim
                                    i64 2, label %present ]
claim:
  %pair = cmpxchg ptr %status, i64 0, i64 1 seq_cst seq_cst
  %winner = extractvalue { i64, i1 } %pair, 1
  br i1 %winner, label %initialize, label %check
initialize:
  store atomic i64 %new, ptr %data seq_cst, align 8
  store atomic i64 2, ptr %status seq_cst, align 8
  ret i1 true
present:
  ret i1 false
}

define internal { i64, i64 } @gown.atomic.Value.Load(ptr %slot) {
entry:
  %state = load ptr, ptr %slot, align 8
  %missing = icmp eq ptr %state, null
  br i1 %missing, label %empty, label %check
check:
  %status = getelementptr i64, ptr %state, i64 2
  %stage = load atomic i64, ptr %status seq_cst, align 8
  %ready = icmp eq i64 %stage, 2
  br i1 %ready, label %load, label %empty
load:
  %data = getelementptr i64, ptr %state, i64 3
  %value = load atomic i64, ptr %data seq_cst, align 8
  %result = insertvalue { i64, i64 } { i64 0, i64 1 }, i64 %value, 0
  ret { i64, i64 } %result
empty:
  ret { i64, i64 } zeroinitializer
}

define internal void @gown.atomic.Value.Store(ptr %slot, i64 %new) {
entry:
  %state = call ptr @sync.ensure(ptr %slot)
  %first = call i1 @atomic.publish(ptr %state, i64 %new)
  br i1 %first, label %done, label %replace
replace:
  %data = getelementptr i64, ptr %state, i64 3
  store atomic i64 %new, ptr %data seq_cst, align 8
  br label %done
done:
  ret void
}

define internal { i64, i64 } @gown.atomic.Value.Swap(ptr %slot, i64 %new) {
entry:
  %state = call ptr @sync.ensure(ptr %slot)
  %first = call i1 @atomic.publish(ptr %state, i64 %new)
  br i1 %first, label %empty, label %replace
empty:
  ret { i64, i64 } zeroinitializer
replace:
  %data = getelementptr i64, ptr %state, i64 3
  %old = atomicrmw xchg ptr %data, i64 %new seq_cst, align 8
  %result = insertvalue { i64, i64 } { i64 0, i64 1 }, i64 %old, 0
  ret { i64, i64 } %result
}

define internal i64 @gown.internal.atomicValueInit(ptr %slot, i64 %new) {
  %state = call ptr @sync.ensure(ptr %slot)
  %first = call i1 @atomic.publish(ptr %state, i64 %new)
  %ok = zext i1 %first to i64
  ret i64 %ok
}

define internal i64 @gown.atomic.Value.CompareAndSwap(ptr %slot, i64 %old, i64 %new) {
entry:
  %state = load ptr, ptr %slot, align 8
  %missing = icmp eq ptr %state, null
  br i1 %missing, label %empty, label %check
check:
  %status = getelementptr i64, ptr %state, i64 2
  %stage = load atomic i64, ptr %status seq_cst, align 8
  %ready = icmp eq i64 %stage, 2
  br i1 %ready, label %compare, label %empty
compare:
  %data = getelementptr i64, ptr %state, i64 3
  %pair = cmpxchg ptr %data, i64 %old, i64 %new seq_cst seq_cst
  %success = extractvalue { i64, i1 } %pair, 1
  %ok = zext i1 %success to i64
  ret i64 %ok
empty:
  ret i64 0
}
