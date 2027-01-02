; Copyright 2009 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/sync/once.go.
; See compiler/gownc/src/llvm/scheduler/LICENSE and PATENTS.
;
; The third word of a shared state records unstarted (0), running (1)
; or complete (2). A successful claim only starts the callback. A caller
; that loses the claim must still observe the release after it returns.
define internal i64 @gown.sync.onceEnter(ptr %slot) {
entry:
  %g = call ptr @sync.ensure(ptr %slot)
  %state = getelementptr i64, ptr %g, i64 2
  %old = load atomic i64, ptr %state acquire, align 8
  switch i64 %old, label %wait [
    i64 0, label %claim
    i64 2, label %done
  ]
claim:
  %pair = cmpxchg ptr %state, i64 0, i64 1 acq_rel acquire
  %won = extractvalue { i64, i1 } %pair, 1
  br i1 %won, label %start, label %wait
start:
  ret i64 1
wait:
  %current = load atomic i64, ptr %state acquire, align 8
  %complete = icmp eq i64 %current, 2
  br i1 %complete, label %done, label %pause
pause:
  call i32 @HOST_YIELD()
  br label %wait
done:
  ret i64 0
}

define internal void @gown.sync.onceDone(ptr %slot) {
  %g = load ptr, ptr %slot, align 8
  %state = getelementptr i64, ptr %g, i64 2
  store atomic i64 2, ptr %state release, align 8
  ret void
}
