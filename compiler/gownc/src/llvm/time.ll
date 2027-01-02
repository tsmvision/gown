; Contexts and timers are receive-only handles. A normal channel leaves
; word 1 zero in modules that use the selection lock. Special handles set
; it to the metadata following their single payload slot. The prefix is
; [parent handle, absolute time, cause]. Causes 0/1/2 are active, canceled
; and deadline. A one-shot time.After uses 3 until it fires and 4 afterward.
; A negative state stores the negated period of a recurring time.Tick.
@.context.canceled = private constant [17 x i8] c"context canceled\00"
@.context.deadline = private constant [26 x i8] c"context deadline exceeded\00"

define internal ptr @time.meta(ptr %p) {
entry:
  %field = getelementptr i64, ptr %p, i64 1
  %meta = load ptr, ptr %field, align 8
  ret ptr %meta
}

define internal ptr @time.parent(ptr %p) {
entry:
  %meta = call ptr @time.meta(ptr %p)
  %plain = icmp eq ptr %meta, null
  br i1 %plain, label %none, label %parent
none:
  ret ptr null
parent:
  %value = load ptr, ptr %meta, align 8
  ret ptr %value
}

define internal i64 @time.size(ptr %p, i64 %size) {
entry:
  %meta = call ptr @time.meta(ptr %p)
  %plain = icmp eq ptr %meta, null
  %result = select i1 %plain, i64 %size, i64 0
  ret i64 %result
}

define internal i64 @time.deadline(i64 %delay) {
entry:
  %now = call i64 @clock.now()
  %positive = icmp sgt i64 %delay, 0
  %delta = select i1 %positive, i64 %delay, i64 0
  %sum = add i64 %now, %delta
  %overflow = icmp slt i64 %sum, %now
  %deadline = select i1 %overflow, i64 9223372036854775807, i64 %sum
  ret i64 %deadline
}

define internal ptr @time.create(ptr %parent, i64 %when, i64 %cause) {
entry:
  %single = icmp eq i64 %cause, 3
  %repeats = icmp slt i64 %cause, 0
  %timer = or i1 %single, %repeats
  %cap = zext i1 %timer to i64
  ; Contexts also carry an immutable wrapper kind and an integer pair.
  %words = select i1 %timer, i64 6, i64 1
  %timed = icmp eq i64 %cause, 2
  %contextWords = select i1 %timed, i64 16, i64 10
  %private = select i1 %timer, i64 3, i64 %contextWords
  %allocation = add i64 %words, %private
  %p = call ptr @chan.make(i64 %cap, i64 %allocation, ptr null)
  %stride = getelementptr i64, ptr %p, i64 6
  store i64 %words, ptr %stride, align 8
  %field = getelementptr i64, ptr %p, i64 1
  %slot = getelementptr i64, ptr %p, i64 8
  %meta = getelementptr i64, ptr %slot, i64 %words
  store ptr %meta, ptr %field, align 8
  store ptr %parent, ptr %meta, align 8
  %deadline = getelementptr i64, ptr %meta, i64 1
  store i64 %when, ptr %deadline, align 8
  %state = getelementptr i64, ptr %meta, i64 2
  store i64 %cause, ptr %state, align 8
  ret ptr %p
}

; Called under the selection lock. No background timer thread retains
; a channel. The last release also releases the parent chain iteratively.
define internal void @time.observe(ptr %p) {
entry:
  %meta = call ptr @time.meta(ptr %p)
  %plain = icmp eq ptr %meta, null
  br i1 %plain, label %done, label %special
special:
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %finished = icmp ne i64 %closed, 0
  %state = getelementptr i64, ptr %meta, i64 2
  %cause = load i64, ptr %state, align 8
  %fired = icmp eq i64 %cause, 4
  %settled = or i1 %finished, %fired
  br i1 %settled, label %done, label %inspect
inspect:
  %single = icmp eq i64 %cause, 3
  %periodic = icmp slt i64 %cause, 0
  %timer = or i1 %single, %periodic
  %now = call i64 @clock.now()
  %deadline = getelementptr i64, ptr %meta, i64 1
  %limit = load i64, ptr %deadline, align 8
  br i1 %timer, label %tick, label %walk
tick:
  %due = icmp sge i64 %now, %limit
  br i1 %due, label %fire, label %done
fire:
  %count = getelementptr i64, ptr %p, i64 4
  %queued = load i64, ptr %count, align 8
  %full = icmp ne i64 %queued, 0
  ; A failed select probe can leave the oldest tick pending.
  br i1 %full, label %advance, label %publish
publish:
  %data = getelementptr i64, ptr %p, i64 8
  ; If observation was delayed, report the scheduled time.
  %wall = call %instant @clock.wall(i64 %now)
  %lag = sub i64 %limit, %now
  %stamp.due = call %instant @time.shift(%instant %wall, i64 %lag)
  store %instant %stamp.due, ptr %data, align 8
  store i64 1, ptr %count, align 8
  br i1 %periodic, label %advance, label %once
once:
  store i64 4, ptr %state, align 8
  br label %done
advance:
  ; Skip missed periods without looping or drifting from the first deadline.
  %period = sub i64 0, %cause
  %late = sub i64 %now, %limit
  %phase = urem i64 %late, %period
  %wait = sub i64 %period, %phase
  %following = call i64 @llvm.sadd.sat.i64(i64 %now, i64 %wait)
  store i64 %following, ptr %deadline, align 8
  br label %done
walk:
  %current = phi ptr [ %meta, %inspect ], [ %next, %ancestor ]
  %earliest = phi i64 [ %limit, %inspect ], [ %time, %ancestor ]
  %reason = phi i64 [ %cause, %inspect ], [ %event, %ancestor ]
  %winner = phi ptr [ %meta, %inspect ], [ %selected, %ancestor ]
  %outer = load ptr, ptr %current, align 8
  %parent = call ptr @context.signal(ptr %outer)
  %root = icmp eq ptr %parent, null
  br i1 %root, label %resolve, label %ancestor
ancestor:
  %next = call ptr @time.meta(ptr %parent)
  %stamp = getelementptr i64, ptr %next, i64 1
  %when = load i64, ptr %stamp, align 8
  %kind = getelementptr i64, ptr %next, i64 2
  %why = load i64, ptr %kind, align 8
  %exists = icmp ne i64 %why, 0
  %before = call i1 @context.precedes(ptr %next, ptr %winner, i64 %when, i64 %earliest)
  %use = and i1 %exists, %before
  %time = select i1 %use, i64 %when, i64 %earliest
  %event = select i1 %use, i64 %why, i64 %reason
  %selected = select i1 %use, ptr %next, ptr %winner
  br label %walk
resolve:
  %armed = icmp ne i64 %reason, 0
  %elapsed = icmp sge i64 %now, %earliest
  %end = and i1 %armed, %elapsed
  br i1 %end, label %close, label %done
close:
  call void @context.inherit(ptr %meta, ptr %winner)
  store i64 %earliest, ptr %deadline, align 8
  store i64 %reason, ptr %state, align 8
  store i64 1, ptr %flag, align 8
  br label %done
done:
  ret void
}

define internal ptr @gown.context.Background() {
  ret ptr null
}

define internal { ptr, ptr } @context.pair(ptr %p) {
entry:
  %cancel = call ptr @chan.retain(ptr %p)
  %a = insertvalue { ptr, ptr } zeroinitializer, ptr %p, 0
  %b = insertvalue { ptr, ptr } %a, ptr %cancel, 1
  ret { ptr, ptr } %b
}

define internal { ptr, ptr } @gown.context.WithCancel(ptr %parent) {
entry:
  %ctx = call ptr @time.create(ptr %parent, i64 9223372036854775807, i64 0)
  %pair = call { ptr, ptr } @context.pair(ptr %ctx)
  ret { ptr, ptr } %pair
}

; Project calendar deadlines onto the monotonic clock once at registration.
define internal i64 @time.project(%instant %stamp) {
entry:
  %sec = extractvalue %instant %stamp, 0
  %ns = extractvalue %instant %stamp, 1
  %live = extractvalue %instant %stamp, 5
  %valid = icmp ne i64 %live, 0
  %mono = extractvalue %instant %stamp, 4
  br i1 %valid, label %finish, label %project
project:
  %now = call i64 @clock.now()
  %wall = call %instant @clock.wall(i64 %now)
  %s = extractvalue %instant %wall, 0
  %n = extractvalue %instant %wall, 1
  ; Widen before subtracting so a far future deadline cannot wrap into the past.
  %end = sext i64 %sec to i128
  %begin = sext i64 %s to i128
  %seconds = sub i128 %end, %begin
  %base = mul i128 %seconds, 1000000000
  %fraction = sub i64 %ns, %n
  %delta = sext i64 %fraction to i128
  %duration = add i128 %base, %delta
  %past = icmp sle i128 %duration, 0
  %huge = icmp sgt i128 %duration, 9223372036854775807
  %small = trunc i128 %duration to i64
  %delay = select i1 %huge, i64 9223372036854775807, i64 %small
  %future = call i64 @llvm.sadd.sat.i64(i64 %now, i64 %delay)
  %projected = select i1 %past, i64 -1, i64 %future
  br label %finish
finish:
  %result = phi i64 [ %mono, %entry ], [ %projected, %project ]
  ret i64 %result
}

define internal void @gown.context.cancel(ptr %holder) {
  call void @gown.context.cancelCause(ptr %holder, %error zeroinitializer)
  ret void
}

define internal void @gown.context.cancelCause(ptr %holder, %error %custom) {
entry:
  %p = load ptr, ptr %holder, align 8
  %valid = icmp ne ptr %p, null
  call void @buf.check(i1 %valid)
  call void @chan.lock(ptr %p)
  call void @time.observe(ptr %p)
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %active = icmp eq i64 %closed, 0
  br i1 %active, label %cancel, label %done
cancel:
  %now = call i64 @clock.now()
  %meta = call ptr @time.meta(ptr %p)
  %deadline = getelementptr i64, ptr %meta, i64 1
  call void @context.record(ptr %meta, %error %custom)
  store i64 %now, ptr %deadline, align 8
  %state = getelementptr i64, ptr %meta, i64 2
  store i64 1, ptr %state, align 8
  store i64 1, ptr %flag, align 8
  br label %done
done:
  call void @chan.unlock(ptr %p)
  ret void
}

define internal ptr @gown.context.Context.Done(ptr %holder) {
entry:
  %first = load ptr, ptr %holder, align 8
  %p = call ptr @context.signal(ptr %first)
  %ch = call ptr @chan.retain(ptr %p)
  ret ptr %ch
}

define internal %error @gown.context.Context.Err(ptr %holder) {
entry:
  %first = load ptr, ptr %holder, align 8
  %p = call ptr @context.signal(ptr %first)
  %background = icmp eq ptr %p, null
  br i1 %background, label %none, label %read
read:
  call void @chan.lock(ptr %p)
  call void @time.observe(ptr %p)
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %meta = call ptr @time.meta(ptr %p)
  %state = getelementptr i64, ptr %meta, i64 2
  %cause = load i64, ptr %state, align 8
  call void @chan.unlock(ptr %p)
  %active = icmp eq i64 %closed, 0
  br i1 %active, label %none, label %finish
finish:
  %timeout = icmp eq i64 %cause, 2
  %text = select i1 %timeout, ptr @.context.deadline, ptr @.context.canceled
  %err = insertvalue %error zeroinitializer, ptr %text, 0
  ret %error %err
none:
  ret %error zeroinitializer
}

; Seconds from year 1, nanoseconds, offset and zone, monotonic reading and
; validity. A separate flag preserves a valid zero reading at system boot.
define internal %instant @gown.time.compose(i64 %sec, i64 %ns, i64 %offset, i64 %zone, i64 %mono, i64 %live) {
  %a = insertvalue %instant zeroinitializer, i64 %sec, 0
  %b = insertvalue %instant %a, i64 %ns, 1
  %c = insertvalue %instant %b, i64 %offset, 2
  %d = insertvalue %instant %c, i64 %zone, 3
  %e = insertvalue %instant %d, i64 %mono, 4
  %out = insertvalue %instant %e, i64 %live, 5
  ret %instant %out
}

define internal { i64, i64, i64, i64, i64, i64 } @gown.time.parts(ptr %t) {
  %out = load { i64, i64, i64, i64, i64, i64 }, ptr %t, align 8
  ret { i64, i64, i64, i64, i64, i64 } %out
}

; A location is an opaque pair of signed words. Keep the abbreviation
; in the low half. Zero denotes UTC, all ones denotes the host location.
define internal i128 @gown.time.buildLocation(i64 %offset, i64 %zone) {
  %z = zext i64 %zone to i128
  %o = zext i64 %offset to i128
  %upper = shl i128 %o, 64
  %code = or i128 %upper, %z
  %local = icmp eq i64 %zone, -1
  %location = select i1 %local, i128 -1, i128 %code
  ret i128 %location
}

define internal { i64, i64 } @gown.time.locationParts(ptr %p) {
  %location = load i128, ptr %p, align 8
  %zone = trunc i128 %location to i64
  %upper = lshr i128 %location, 64
  %raw = trunc i128 %upper to i64
  %local = icmp eq i64 %zone, -1
  %offset = select i1 %local, i64 0, i64 %raw
  %a = insertvalue { i64, i64 } zeroinitializer, i64 %offset, 0
  %b = insertvalue { i64, i64 } %a, i64 %zone, 1
  ret { i64, i64 } %b
}

define internal %instant @gown.time.Now() {
  %now = call i64 @clock.now()
  %stamp = call %instant @clock.wall(i64 %now)
  ret %instant %stamp
}

; Time.Add and addSec from go1.27.5 src/time/time.go.
; Copyright 2009 The Go Authors. See src/slices/LICENSE and PATENTS.
declare i64 @llvm.sadd.sat.i64(i64, i64)
define internal %instant @time.shift(%instant %start, i64 %delay) {
  %sec = extractvalue %instant %start, 0
  %ns = extractvalue %instant %start, 1
  %mono = extractvalue %instant %start, 4
  %live = extractvalue %instant %start, 5
  %whole = sdiv i64 %delay, 1000000000
  %part = srem i64 %delay, 1000000000
  %sum = add i64 %ns, %part
  %over = icmp sge i64 %sum, 1000000000
  %under = icmp slt i64 %sum, 0
  %carry = zext i1 %over to i64
  %adjust = select i1 %under, i64 -1, i64 %carry
  %delta = mul i64 %adjust, 1000000000
  %change = add i64 %whole, %adjust
  %sumsec = call i64 @llvm.sadd.sat.i64(i64 %sec, i64 %change)
  %wrapped = add i64 %sec, %change
  %overflow = icmp ne i64 %sumsec, %wrapped
  %neg = icmp slt i64 %change, 0
  %low = and i1 %neg, %overflow
  %newsec = select i1 %low, i64 -9223372036854775807, i64 %sumsec
  %newns = sub i64 %sum, %delta
  %ticks = call i64 @llvm.sadd.sat.i64(i64 %mono, i64 %delay)
  %raw = add i64 %mono, %delay
  %fits = icmp eq i64 %raw, %ticks
  ; Go's 33-bit wall seconds fit from 1885-01-01 through part of 2157.
  %wall = sub i64 %newsec, 59453308800
  %inrange = icmp ult i64 %wall, 8589934592
  %keep = and i1 %inrange, %fits
  %active = icmp ne i64 %live, 0
  %valid = and i1 %keep, %active
  %flag = zext i1 %valid to i64
  %reading = select i1 %valid, i64 %ticks, i64 0
  %a = insertvalue %instant %start, i64 %newsec, 0
  %b = insertvalue %instant %a, i64 %newns, 1
  %c = insertvalue %instant %b, i64 %reading, 4
  %out = insertvalue %instant %c, i64 %flag, 5
  ret %instant %out
}

define internal %instant @gown.time.Time.Add(ptr %instant.ptr, i64 %delay) {
  %start = load %instant, ptr %instant.ptr, align 8
  %out = call %instant @time.shift(%instant %start, i64 %delay)
  ret %instant %out
}

define internal i64 @gown.time.Duration(i64 %n) {
  ret i64 %n
}

define internal ptr @gown.time.timerChannel(i64 %duration, i64 %period) {
  %when = call i64 @time.deadline(i64 %duration)
  %single = icmp eq i64 %period, 0
  %neg = sub i64 0, %period
  %state = select i1 %single, i64 3, i64 %neg
  %channel = call ptr @time.create(ptr null, i64 %when, i64 %state)
  ret ptr %channel
}

; Channel-backed timers from go1.27.5 src/time/sleep.go, tick.go and
; runtime/time.go. Copyright 2009 The Go Authors. See src/slices/LICENSE.
define internal ptr @gown.time.NewTimer(i64 %delay) {
  %p = call ptr @gown.time.timerChannel(i64 %delay, i64 0)
  ret ptr %p
}

define internal ptr @gown.time.NewTicker(i64 %period) {
  %ok = icmp sgt i64 %period, 0
  call void @buf.check(i1 %ok)
  %p = call ptr @gown.time.timerChannel(i64 %period, i64 %period)
  ret ptr %p
}

; C is a read-only projection. Retain the channel independently of the
; unique timer owner, including when the channel escapes to a worker.
define internal ptr @gown.time.timerOutput(ptr %holder) {
entry:
  %p = load ptr, ptr %holder, align 8
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %disabled, label %check
check:
  ; Only AfterFunc has a private capture destructor. Its C is always nil.
  %cleanup = getelementptr i64, ptr %p, i64 7
  %drop = load ptr, ptr %cleanup, align 8
  %callback = icmp ne ptr %drop, null
  br i1 %callback, label %disabled, label %retain
disabled:
  ret ptr null
retain:
  %ch = call ptr @chan.retain(ptr %p)
  ret ptr %ch
}

; A pending timestamp that lost a select is still revocable. The same
; lock covers observation, selection, draining a stale slot and rearming.
define internal i64 @time.change(ptr %holder, i64 %delay, i64 %desired) {
entry:
  %p = load ptr, ptr %holder, align 8
  %zero = icmp eq ptr %p, null
  %stop = icmp eq i64 %desired, 4
  br i1 %zero, label %empty, label %replace
empty:
  br i1 %stop, label %inactive, label %initialize
initialize:
  %first = call i64 @time.deadline(i64 %delay)
  %new = call ptr @time.create(ptr null, i64 %first, i64 %desired)
  store ptr %new, ptr %holder, align 8
  br label %inactive
inactive:
  ret i64 0
replace:
  call void @chan.lock(ptr %p)
  %meta = call ptr @time.meta(ptr %p)
  %deadline = getelementptr i64, ptr %meta, i64 1
  %state = getelementptr i64, ptr %meta, i64 2
  %count = getelementptr i64, ptr %p, i64 4
  %cause = load i64, ptr %state, align 8
  ; CHANGE_CALLBACK
  %unread = load i64, ptr %count, align 8
  %armed = icmp ne i64 %cause, 4
  %pending = icmp ne i64 %unread, 0
  %active = or i1 %armed, %pending
  store i64 0, ptr %count, align 8
  store i64 %desired, ptr %state, align 8
  br i1 %stop, label %finish, label %reset
reset:
  %when = call i64 @time.deadline(i64 %delay)
  store i64 %when, ptr %deadline, align 8
  br label %finish
finish:
  call void @chan.unlock(ptr %p)
  %result = zext i1 %active to i64
  ret i64 %result
}

define internal i64 @gown.time.Timer.Stop(ptr %holder) {
  %active = call i64 @time.change(ptr %holder, i64 0, i64 4)
  ret i64 %active
}

define internal i64 @gown.time.Timer.Reset(ptr %holder, i64 %delay) {
  %active = call i64 @time.change(ptr %holder, i64 %delay, i64 3)
  ret i64 %active
}

define internal void @gown.time.Ticker.Stop(ptr %holder) {
  call i64 @time.change(ptr %holder, i64 0, i64 4)
  ret void
}

define internal void @gown.time.Ticker.Reset(ptr %holder, i64 %period) {
  %ok = icmp sgt i64 %period, 0
  call void @buf.check(i1 %ok)
  %neg = sub i64 0, %period
  call i64 @time.change(ptr %holder, i64 %period, i64 %neg)
  ret void
}
