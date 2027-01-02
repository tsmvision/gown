; Copyright 2014 The Go Authors. All rights reserved.
; Adapted from go1.27.5 src/context/context.go. See scheduler/LICENSE and
; PATENTS. Metadata words 3..5 are immutable after publication. The kind
; is 0 for a cancellation source, 1 for a value, 2 for WithoutCancel.
define internal ptr @gown.context.TODO() {
  ret ptr null
}

define internal ptr @context.wrap(ptr %parent, i64 %kind, i64 %key, i64 %value) {
  %p = call ptr @time.create(ptr %parent, i64 9223372036854775807, i64 0)
  %meta = call ptr @time.meta(ptr %p)
  %tag = getelementptr i64, ptr %meta, i64 3
  %k = getelementptr i64, ptr %meta, i64 4
  %v = getelementptr i64, ptr %meta, i64 5
  store i64 %kind, ptr %tag, align 8
  store i64 %key, ptr %k, align 8
  store i64 %value, ptr %v, align 8
  ret ptr %p
}

define internal ptr @gown.context.WithValue(ptr %parent, i64 %key, i64 %value) {
  %p = call ptr @context.wrap(ptr %parent, i64 1, i64 %key, i64 %value)
  ret ptr %p
}

define internal ptr @gown.context.WithoutCancel(ptr %parent) {
  %p = call ptr @context.wrap(ptr %parent, i64 2, i64 0, i64 0)
  ret ptr %p
}

; Signal traversal stops at the first source or cancellation barrier.
; Lookup and last release always traverse the original parent links.
define internal ptr @context.signal(ptr %first) {
entry:
  br label %walk
walk:
  %p = phi ptr [ %first, %entry ], [ %parent, %ascend ]
  %root = icmp eq ptr %p, null
  br i1 %root, label %none, label %inspect
inspect:
  %meta = call ptr @time.meta(ptr %p)
  %tag = getelementptr i64, ptr %meta, i64 3
  %kind = load i64, ptr %tag, align 8
  switch i64 %kind, label %none [ i64 0, label %source
                                  i64 1, label %ascend ]
ascend:
  %parent = load ptr, ptr %meta, align 8
  br label %walk
source:
  ret ptr %p
none:
  ret ptr null
}

define internal { i64, i64 } @gown.context.Context.Value(ptr %holder, i64 %key) {
entry:
  %first = load ptr, ptr %holder, align 8
  br label %walk
walk:
  %p = phi ptr [ %first, %entry ], [ %parent, %ascend ]
  %root = icmp eq ptr %p, null
  br i1 %root, label %miss, label %inspect
inspect:
  %meta = call ptr @time.meta(ptr %p)
  %tag = getelementptr i64, ptr %meta, i64 3
  %kind = load i64, ptr %tag, align 8
  %value = icmp eq i64 %kind, 1
  %k = getelementptr i64, ptr %meta, i64 4
  %actual = load i64, ptr %k, align 8
  %equal = icmp eq i64 %key, %actual
  %hit = and i1 %value, %equal
  br i1 %hit, label %found, label %ascend
ascend:
  %parent = load ptr, ptr %meta, align 8
  br label %walk
found:
  %v = getelementptr i64, ptr %meta, i64 5
  %item = load i64, ptr %v, align 8
  %result = insertvalue { i64, i64 } { i64 0, i64 1 }, i64 %item, 0
  ret { i64, i64 } %result
miss:
  ret { i64, i64 } zeroinitializer
}

; A deadline stays observable after cancellation. In a timer context word
; 4 is a presence bit and words 5..10 hold the original time.Time. The
; mutable event stamp and reason at words 1..2 are separate from this data.
define internal { %instant, i64 } @context.deadline(ptr %first) {
entry:
  br label %walk
walk:
  %start = phi ptr [ %first, %entry ], [ %parent, %ascend ]
  %p = call ptr @context.signal(ptr %start)
  %end = icmp eq ptr %p, null
  br i1 %end, label %none, label %inspect
inspect:
  %meta = call ptr @time.meta(ptr %p)
  %flag = getelementptr i64, ptr %meta, i64 4
  %active = load i64, ptr %flag, align 8
  %timed = icmp ne i64 %active, 0
  br i1 %timed, label %found, label %ascend
ascend:
  %parent = load ptr, ptr %meta, align 8
  br label %walk
found:
  %location = getelementptr i64, ptr %meta, i64 5
  %time = load %instant, ptr %location, align 8
  %out = insertvalue { %instant, i64 } { %instant zeroinitializer, i64 1 }, %instant %time, 0
  ret { %instant, i64 } %out
none:
  ret { %instant, i64 } zeroinitializer
}

define internal { %instant, i64 } @gown.context.Context.Deadline(ptr %holder) {
  %p = load ptr, ptr %holder, align 8
  %result = call { %instant, i64 } @context.deadline(ptr %p)
  ret { %instant, i64 } %result
}

; Use a common monotonic clock if both readings have one. Otherwise
; compare the seconds and nanoseconds directly to avoid overflow.
define internal i1 @context.earlier(%instant %a, %instant %b) {
  %al = extractvalue %instant %a, 5
  %bl = extractvalue %instant %b, 5
  %both = and i64 %al, %bl
  %live = icmp ne i64 %both, 0
  %am = extractvalue %instant %a, 4
  %bm = extractvalue %instant %b, 4
  %tick = icmp slt i64 %am, %bm
  %as = extractvalue %instant %a, 0
  %bs = extractvalue %instant %b, 0
  %an = extractvalue %instant %a, 1
  %bn = extractvalue %instant %b, 1
  %less = icmp slt i64 %as, %bs
  %same = icmp eq i64 %as, %bs
  %fraction = icmp slt i64 %an, %bn
  %wall = select i1 %same, i1 %fraction, i1 %less
  %earlier = select i1 %live, i1 %tick, i1 %wall
  ret i1 %earlier
}

define internal { ptr, ptr } @gown.context.WithDeadline(ptr %parent, %instant %d) {
entry:
  %prior = call { %instant, i64 } @context.deadline(ptr %parent)
  %time = extractvalue { %instant, i64 } %prior, 0
  %ok = extractvalue { %instant, i64 } %prior, 1
  %present = icmp ne i64 %ok, 0
  %before = call i1 @context.earlier(%instant %time, %instant %d)
  %sooner = and i1 %present, %before
  br i1 %sooner, label %inherit, label %create
inherit:
  %child = call { ptr, ptr } @gown.context.WithCancel(ptr %parent)
  ret { ptr, ptr } %child
create:
  %ticks = call i64 @time.project(%instant %d)
  ; An expired deadline becomes active on creation. A parent canceled
  ; before this point takes priority even for a deadline in the past.
  %now = call i64 @clock.now()
  %past = icmp slt i64 %ticks, %now
  %when = select i1 %past, i64 %now, i64 %ticks
  %p = call ptr @time.create(ptr %parent, i64 %when, i64 2)
  %meta = call ptr @time.meta(ptr %p)
  %flag = getelementptr i64, ptr %meta, i64 4
  %location = getelementptr i64, ptr %meta, i64 5
  store i64 1, ptr %flag, align 8
  store %instant %d, ptr %location, align 8
  %out = call { ptr, ptr } @context.pair(ptr %p)
  ret { ptr, ptr } %out
}

define internal { ptr, ptr } @gown.context.WithTimeout(ptr %parent, i64 %duration) {
  %now = call %instant @gown.time.Now()
  %d = call %instant @time.shift(%instant %now, i64 %duration)
  %out = call { ptr, ptr } @gown.context.WithDeadline(ptr %parent, %instant %d)
  ret { ptr, ptr } %out
}
