; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style license.
; Adapted from go1.27.5 src/time/sleep.go and runtime/time.go.
; See src/slices/LICENSE and PATENTS.
;
; The private slot holds the timer metadata, the launch adapter and a
; typed snapshot of the reusable captures. It never enters a receive set.
; 5 = armed, 6 = no waiter, 7 = stopped with a waiter still scheduled.
; Only the selection lock changes state and the monotonic deadline.
define internal ptr @after.make(i64 %delay, i64 %size, ptr %launch, ptr %drop) {
  %padded = add i64 %size, 7
  %words = lshr i64 %padded, 3
  %stride = add i64 %words, 4
  %p = call ptr @chan.make(i64 1, i64 %stride, ptr %drop)
  %meta = call ptr @chan.slot(ptr %p, i64 0)
  %field = getelementptr i64, ptr %p, i64 1
  store ptr %meta, ptr %field, align 8
  ; Keep the private slot occupied until the final reference goes away.
  %count = getelementptr i64, ptr %p, i64 4
  store i64 1, ptr %count, align 8
  %deadline = getelementptr i64, ptr %meta, i64 1
  %state = getelementptr i64, ptr %meta, i64 2
  %adapter = getelementptr i64, ptr %meta, i64 3
  %when = call i64 @time.deadline(i64 %delay)
  store i64 %when, ptr %deadline, align 8
  store i64 5, ptr %state, align 8
  store ptr %launch, ptr %adapter, align 8
  ret ptr %p
}

define internal void @after.submit(ptr %p) {
  %ref = call ptr @chan.retain(ptr %p)
  ; RETAIN_ZONES
  ; SUBMIT_WAITER
  ret void
}

; Called with the selection lock held. Stopping does not join a callback
; that has already begun. Reuse the existing waiter until it retires.
define internal i64 @after.change(ptr %p, ptr %meta, i64 %cause, i64 %delay, i1 %stop) {
entry:
  %state = getelementptr i64, ptr %meta, i64 2
  %active = icmp eq i64 %cause, 5
  %idle = icmp eq i64 %cause, 6
  %was = zext i1 %active to i64
  br i1 %stop, label %cancel, label %reset
cancel:
  %settled = select i1 %idle, i64 6, i64 7
  store i64 %settled, ptr %state, align 8
  call void @chan.unlock(ptr %p)
  ret i64 %was
reset:
  %deadline = getelementptr i64, ptr %meta, i64 1
  %when = call i64 @time.deadline(i64 %delay)
  store i64 %when, ptr %deadline, align 8
  store i64 5, ptr %state, align 8
  call void @chan.unlock(ptr %p)
  br i1 %idle, label %schedule, label %done
schedule:
  call void @after.submit(ptr %p)
  br label %done
done:
  ret i64 %was
}

; Copyright 2014 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/context/context.go. See scheduler/LICENSE and
; PATENTS. 8 is a stoppable registration. 9 means the worker owns the packet.
define internal void @after.schedule(ptr %p, ptr %context, i1 %onCancel) {
entry:
  br i1 %onCancel, label %associate, label %submit
associate:
  %meta = call ptr @time.meta(ptr %p)
  store ptr %context, ptr %meta, align 8
  %state = getelementptr i64, ptr %meta, i64 2
  store i64 8, ptr %state, align 8
  ; An inert root or a cancellation barrier can never fire.
  %source = call ptr @context.signal(ptr %context)
  %nil = icmp eq ptr %source, null
  br i1 %nil, label %done, label %submit
submit:
  call void @after.submit(ptr %p)
  br label %done
done:
  ret void
}

; Both the waiter and the stop function observe cancellation under the
; selection lock. A completed cancellation wins even before the waiter runs.
define internal i1 @after.pending(ptr %meta) {
entry:
  %parent = load ptr, ptr %meta, align 8
  %p = call ptr @context.signal(ptr %parent)
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %inert, label %check
inert:
  ret i1 true
check:
  call void @time.observe(ptr %p)
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %pending = icmp eq i64 %closed, 0
  ret i1 %pending
}

define internal i64 @gown.context.stopAfter(ptr %holder) {
entry:
  %p = load ptr, ptr %holder, align 8
  %meta = call ptr @time.meta(ptr %p)
  %state = getelementptr i64, ptr %meta, i64 2
  call void @chan.lock(ptr %p)
  %status = load i64, ptr %state, align 8
  %armed = icmp eq i64 %status, 8
  br i1 %armed, label %check, label %lost
check:
  %pending = call i1 @after.pending(ptr %meta)
  br i1 %pending, label %stop, label %lost
stop:
  store i64 7, ptr %state, align 8
  call void @chan.unlock(ptr %p)
  ret i64 1
lost:
  call void @chan.unlock(ptr %p)
  ret i64 0
}

define internal WAITER_TYPE @after.wait(ptr %p) {
entry:
  %meta = call ptr @time.meta(ptr %p)
  %deadline = getelementptr i64, ptr %meta, i64 1
  %state = getelementptr i64, ptr %meta, i64 2
  br label %check
check:
  call void @chan.lock(ptr %p)
  %status = load i64, ptr %state, align 8
  %watch = icmp eq i64 %status, 8
  %timer = icmp eq i64 %status, 5
  %armed = or i1 %watch, %timer
  br i1 %watch, label %context, label %clock
context:
  %waiting = call i1 @after.pending(ptr %meta)
  br i1 %waiting, label %pause, label %retire
clock:
  %now = call i64 @clock.now()
  %when = load i64, ptr %deadline, align 8
  %early = icmp slt i64 %now, %when
  %pending = and i1 %armed, %early
  br i1 %pending, label %pause, label %retire
pause:
  call void @chan.unlock(ptr %p)
  ; WAIT_UNTIL_TICK
  br label %check
retire:
  %settled = select i1 %watch, i64 9, i64 6
  store i64 %settled, ptr %state, align 8
  call void @chan.unlock(ptr %p)
  br i1 %armed, label %fire, label %done
fire:
  %adapter = getelementptr i64, ptr %meta, i64 3
  %launch = load ptr, ptr %adapter, align 8
  call void %launch(ptr %meta)
  br label %done
done:
  call void @chan.release(ptr %p)
  ; RELEASE_ZONES
  ret WAITER_RETURN
}
