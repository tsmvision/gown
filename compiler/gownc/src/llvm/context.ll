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
