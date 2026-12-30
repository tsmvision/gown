; A channel is a shared allocation of machine words. Each pending
; operation owns a reference. Queue metadata and payload use the same lock.
; [references, lock, capacity, head, count, closed, stride, drop, payload...]
declare i32 @HOST_YIELD()

define internal ptr @chan.make(i64 %capacity, i64 %stride, ptr %drop) {
entry:
  %max = udiv i64 MAX_CHANNEL_WORDS, %stride
  %fits = icmp ule i64 %capacity, %max
  call void @buf.check(i1 %fits)
  %sync = icmp eq i64 %capacity, 0
  %slots = select i1 %sync, i64 1, i64 %capacity
  %payload = mul i64 %slots, %stride
  %words = add i64 %payload, 8
  %allocation = call %buf @buf.make(i64 %words, i64 %words, i64 8)
  %p = extractvalue %buf %allocation, 0
  store i64 1, ptr %p, align 8
  %cap = getelementptr i64, ptr %p, i64 2
  store i64 %capacity, ptr %cap, align 8
  %width = getelementptr i64, ptr %p, i64 6
  store i64 %stride, ptr %width, align 8
  %cleanup = getelementptr i64, ptr %p, i64 7
  store ptr %drop, ptr %cleanup, align 8
  ret ptr %p
}

define internal ptr @chan.slot(ptr %p, i64 %index) {
entry:
  %width = getelementptr i64, ptr %p, i64 6
  %stride = load i64, ptr %width, align 8
  %data = getelementptr i64, ptr %p, i64 8
  %offset = mul i64 %stride, %index
  %slot = getelementptr i64, ptr %data, i64 %offset
  ret ptr %slot
}

; Only descriptors move. The previous slot becomes inactive when count or
; head changes. No copy of the backing allocation or second owner exists.
define internal void @chan.transfer(ptr %p, ptr %destination, ptr %source) {
entry:
  %width = getelementptr i64, ptr %p, i64 6
  %stride = load i64, ptr %width, align 8
  %bytes = mul i64 %stride, 8
  call void @llvm.memcpy.p0.p0.i64(ptr %destination, ptr %source, i64 %bytes, i1 false)
  ret void
}

define internal ptr @chan.retain(ptr %p) {
entry:
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %done, label %retain
retain:
  %refs = atomicrmw add ptr %p, i64 1 monotonic
  %ok = icmp ult i64 %refs, 9223372036854775807
  call void @buf.check(i1 %ok)
  br label %done
done:
  ret ptr %p
}

define internal void @chan.release(ptr %first) {
entry:
  br label %next.handle
next.handle:
  %p = phi ptr [ %first, %entry ], [ %parent, %free ]
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %done, label %release
release:
  %refs = atomicrmw sub ptr %p, i64 1 acq_rel
  %last = icmp eq i64 %refs, 1
  br i1 %last, label %check, label %done
check:
  ; No pending operation can remain on the last release. Only the active
  ; segment of a buffered ring can still own unread messages.
  %cleanup = getelementptr i64, ptr %p, i64 7
  %drop = load ptr, ptr %cleanup, align 8
  %owns = icmp ne ptr %drop, null
  %cap.ptr = getelementptr i64, ptr %p, i64 2
  %cap = load i64, ptr %cap.ptr, align 8
  %buffered = icmp ne i64 %cap, 0
  %drain = and i1 %owns, %buffered
  br i1 %drain, label %queue, label %free
queue:
  %head.ptr = getelementptr i64, ptr %p, i64 3
  %head = load i64, ptr %head.ptr, align 8
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %count = load i64, ptr %count.ptr, align 8
  br label %loop
loop:
  %i = phi i64 [ 0, %queue ], [ %next, %discard ]
  %more = icmp ult i64 %i, %count
  br i1 %more, label %discard, label %free
discard:
  %index = add i64 %head, %i
  %offset = urem i64 %index, %cap
  %slot = call ptr @chan.slot(ptr %p, i64 %offset)
  call void %drop(ptr %slot)
  %next = add i64 %i, 1
  br label %loop
free:
  %parent = call ptr @time.parent(ptr %p)
  %allocation = insertvalue %buf zeroinitializer, ptr %p, 0
  call void @buf.drop(%buf %allocation)
  br label %next.handle
done:
  ret void
}

; Yield while blocked. A nil handle never becomes ready. The task scheduler
; can replace these waits without changing the representation of a handle.
define internal void @chan.lock(ptr %p) {
entry:
  %nil = icmp eq ptr %p, null
  %lock = call ptr @chan.mutex(ptr %p)
  br i1 %nil, label %wait, label %try
try:
  %result = cmpxchg ptr %lock, i64 0, i64 1 acquire monotonic
  %acquired = extractvalue { i64, i1 } %result, 1
  br i1 %acquired, label %done, label %wait
wait:
  call i32 @HOST_YIELD()
  br i1 %nil, label %wait, label %try
done:
  ret void
}

define internal void @chan.unlock(ptr %p) {
entry:
  %lock = call ptr @chan.mutex(ptr %p)
  store atomic i64 0, ptr %lock release, align 8
  ret void
}

define internal i64 @chan.size(ptr %p, i1 %capacity) {
entry:
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %empty, label %read
empty:
  ret i64 0
read:
  call void @chan.lock(ptr %p)
  %cap.ptr = getelementptr i64, ptr %p, i64 2
  %cap = load i64, ptr %cap.ptr, align 8
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %count = load i64, ptr %count.ptr, align 8
  %sync = icmp eq i64 %cap, 0
  %len = select i1 %sync, i64 0, i64 %count
  %size = select i1 %capacity, i64 %cap, i64 %len
  %result = call i64 @time.size(ptr %p, i64 %size)
  call void @chan.unlock(ptr %p)
  ret i64 %result
}

define internal void @chan.close(ptr %p) {
entry:
  %valid = icmp ne ptr %p, null
  call void @buf.check(i1 %valid)
  call void @chan.lock(ptr %p)
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %open = icmp eq i64 %closed, 0
  call void @buf.check(i1 %open)
  store i64 1, ptr %flag, align 8
  ; NOTIFY_WAITERS
  call void @chan.unlock(ptr %p)
  call void @chan.release(ptr %p)
  ret void
}
