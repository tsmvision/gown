; Contexts and timers are receive-only handles. A normal channel leaves
; word 1 zero in modules that use the selection lock. Special handles set
; it to the three words following their single payload slot:
; [parent handle, absolute time, cause]. Causes 0/1/2 are active, canceled
; and deadline. A one-shot time.After uses 3 until it fires and 4 afterward.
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
  %timer = icmp eq i64 %cause, 3
  %cap = zext i1 %timer to i64
  ; Use four words for one payload and its private metadata, then set
  ; the public transfer width to one word before publishing the handle.
  %p = call ptr @chan.make(i64 %cap, i64 4, ptr null)
  %stride = getelementptr i64, ptr %p, i64 6
  store i64 1, ptr %stride, align 8
  %field = getelementptr i64, ptr %p, i64 1
  %meta = getelementptr i64, ptr %p, i64 9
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
  %timer = icmp eq i64 %cause, 3
  %now = call i64 @clock.now()
  %deadline = getelementptr i64, ptr %meta, i64 1
  %limit = load i64, ptr %deadline, align 8
  br i1 %timer, label %tick, label %walk
tick:
  %due = icmp sge i64 %now, %limit
  br i1 %due, label %fire, label %done
fire:
  %data = getelementptr i64, ptr %p, i64 8
  store i64 %limit, ptr %data, align 8
  %count = getelementptr i64, ptr %p, i64 4
  store i64 1, ptr %count, align 8
  store i64 4, ptr %state, align 8
  br label %done
walk:
  %current = phi ptr [ %meta, %inspect ], [ %next, %ancestor ]
  %earliest = phi i64 [ %limit, %inspect ], [ %time, %ancestor ]
  %reason = phi i64 [ %cause, %inspect ], [ %event, %ancestor ]
  %parent = load ptr, ptr %current, align 8
  %root = icmp eq ptr %parent, null
  br i1 %root, label %resolve, label %ancestor
ancestor:
  %next = call ptr @time.meta(ptr %parent)
  %stamp = getelementptr i64, ptr %next, i64 1
  %when = load i64, ptr %stamp, align 8
  %kind = getelementptr i64, ptr %next, i64 2
  %why = load i64, ptr %kind, align 8
  %exists = icmp ne i64 %why, 0
  %before = icmp sle i64 %when, %earliest
  %use = and i1 %exists, %before
  %time = select i1 %use, i64 %when, i64 %earliest
  %event = select i1 %use, i64 %why, i64 %reason
  br label %walk
resolve:
  %armed = icmp ne i64 %reason, 0
  %elapsed = icmp sge i64 %now, %earliest
  %end = and i1 %armed, %elapsed
  br i1 %end, label %close, label %done
close:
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

define internal { ptr, ptr } @gown.context.WithTimeout(ptr %parent, i64 %duration) {
entry:
  %when = call i64 @time.deadline(i64 %duration)
  %ctx = call ptr @time.create(ptr %parent, i64 %when, i64 2)
  %pair = call { ptr, ptr } @context.pair(ptr %ctx)
  ret { ptr, ptr } %pair
}

define internal void @gown.context.cancel(ptr %holder) {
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
  %p = load ptr, ptr %holder, align 8
  %ch = call ptr @chan.retain(ptr %p)
  ret ptr %ch
}

define internal %error @gown.context.Context.Err(ptr %holder) {
entry:
  %p = load ptr, ptr %holder, align 8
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

define internal i64 @gown.time.Now() {
  %now = call i64 @clock.now()
  ret i64 %now
}

declare i64 @llvm.sadd.sat.i64(i64, i64)
define internal i64 @gown.time.Time.Add(ptr %instant, i64 %delay) {
  %start = load i64, ptr %instant, align 8
  %sum = call i64 @llvm.sadd.sat.i64(i64 %start, i64 %delay)
  ret i64 %sum
}

define internal i64 @gown.time.Duration(i64 %n) {
  ret i64 %n
}

define internal i64 @gown.time.Since(i64 %start) {
  %now = call i64 @clock.now()
  %elapsed = sub i64 %now, %start
  ret i64 %elapsed
}

define internal ptr @gown.time.After(i64 %duration) {
  %when = call i64 @time.deadline(i64 %duration)
  %channel = call ptr @time.create(ptr null, i64 %when, i64 3)
  ret ptr %channel
}
