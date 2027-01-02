; The test owns a cancel reference. The other reference from WithCancel
; goes to the first caller. Later calls retain the same context.
define internal ptr @gown.internal.testing.testContext(ptr %slot) {
entry:
  %saved = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %saved, null
  br i1 %empty, label %new, label %again
new:
  %pair = call { ptr, ptr } @gown.context.WithCancel(ptr null)
  %ctx = extractvalue { ptr, ptr } %pair, 0
  %cancel = extractvalue { ptr, ptr } %pair, 1
  store ptr %cancel, ptr %slot, align 8
  ret ptr %ctx
again:
  %held = call ptr @chan.retain(ptr %saved)
  ret ptr %held
}

define internal void @gown.internal.testing.cancelTestContext(ptr %holder) {
entry:
  %ctx = load ptr, ptr %holder, align 8
  %empty = icmp eq ptr %ctx, null
  br i1 %empty, label %done, label %cancel
cancel:
  call void @gown.context.cancel(ptr %holder)
  call void @chan.release(ptr %ctx)
  br label %done
done:
  ret void
}
