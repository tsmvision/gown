; A scalar channel is a shared allocation of machine words. Each pending
; operation owns a reference. Queue metadata and payload use the same lock.
; [references, lock, capacity, head, count, closed, payload...]
declare i32 @HOST_YIELD()

define internal ptr @chan.make(i64 %capacity) {
entry:
  %fits = icmp ule i64 %capacity, MAX_CHANNEL_CAPACITY
  call void @buf.check(i1 %fits)
  %sync = icmp eq i64 %capacity, 0
  %slots = select i1 %sync, i64 1, i64 %capacity
  %words = add i64 %slots, 6
  %allocation = call %buf @buf.make(i64 %words, i64 %words, i64 8)
  %p = extractvalue %buf %allocation, 0
  store i64 1, ptr %p, align 8
  %cap = getelementptr i64, ptr %p, i64 2
  store i64 %capacity, ptr %cap, align 8
  ret ptr %p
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

define internal void @chan.release(ptr %p) {
entry:
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %done, label %release
release:
  %refs = atomicrmw sub ptr %p, i64 1 acq_rel
  %last = icmp eq i64 %refs, 1
  br i1 %last, label %free, label %done
free:
  %allocation = insertvalue %buf zeroinitializer, ptr %p, 0
  call void @buf.drop(%buf %allocation)
  br label %done
done:
  ret void
}

; Yield while blocked. A nil handle never becomes ready. The task scheduler
; can replace these waits without changing the representation of a handle.
define internal void @chan.lock(ptr %p) {
entry:
  %nil = icmp eq ptr %p, null
  %lock = getelementptr i64, ptr %p, i64 1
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
  %lock = getelementptr i64, ptr %p, i64 1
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
  %result = select i1 %capacity, i64 %cap, i64 %len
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
  call void @chan.unlock(ptr %p)
  call void @chan.release(ptr %p)
  ret void
}

; For capacity zero, count is a handshake: 0 vacant, 1 offered, 2 received.
; Only the sender that made the offer can reset it after the acknowledgement.
define internal void @chan.send(ptr %p, i64 %value) {
entry:
  %flag = getelementptr i64, ptr %p, i64 5
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %cap.ptr = getelementptr i64, ptr %p, i64 2
  %data = getelementptr i64, ptr %p, i64 6
  br label %try
try:
  call void @chan.lock(ptr %p)
  %closed = load i64, ptr %flag, align 8
  %open = icmp eq i64 %closed, 0
  call void @buf.check(i1 %open)
  %count = load i64, ptr %count.ptr, align 8
  %cap = load i64, ptr %cap.ptr, align 8
  %sync = icmp eq i64 %cap, 0
  %limit = select i1 %sync, i64 1, i64 %cap
  %space = icmp ult i64 %count, %limit
  br i1 %space, label %write, label %wait
wait:
  call void @chan.unlock(ptr %p)
  call i32 @HOST_YIELD()
  br label %try
write:
  %head.ptr = getelementptr i64, ptr %p, i64 3
  %head = load i64, ptr %head.ptr, align 8
  %tail = add i64 %head, %count
  %offset = urem i64 %tail, %limit
  %slot = getelementptr i64, ptr %data, i64 %offset
  store i64 %value, ptr %slot, align 8
  %next = add i64 %count, 1
  store i64 %next, ptr %count.ptr, align 8
  br i1 %sync, label %wait.ack, label %done
wait.ack:
  call void @chan.unlock(ptr %p)
  call i32 @HOST_YIELD()
  call void @chan.lock(ptr %p)
  %state = load i64, ptr %count.ptr, align 8
  %accepted = icmp eq i64 %state, 2
  br i1 %accepted, label %reset, label %check
check:
  %end = load i64, ptr %flag, align 8
  %still.open = icmp eq i64 %end, 0
  call void @buf.check(i1 %still.open)
  br label %wait.ack
reset:
  store i64 0, ptr %count.ptr, align 8
  br label %done
done:
  call void @chan.unlock(ptr %p)
  call void @chan.release(ptr %p)
  ret void
}

define internal { i64, i64 } @chan.receive(ptr %p) {
entry:
  %cap.ptr = getelementptr i64, ptr %p, i64 2
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %flag = getelementptr i64, ptr %p, i64 5
  br label %try
try:
  call void @chan.lock(ptr %p)
  %cap = load i64, ptr %cap.ptr, align 8
  %count = load i64, ptr %count.ptr, align 8
  %closed = load i64, ptr %flag, align 8
  %end = icmp ne i64 %closed, 0
  %sync = icmp eq i64 %cap, 0
  %offered = icmp eq i64 %count, 1
  %open = icmp eq i64 %closed, 0
  %handoff = and i1 %offered, %open
  %queued = icmp ne i64 %count, 0
  %ready = select i1 %sync, i1 %handoff, i1 %queued
  br i1 %ready, label %read, label %empty
empty:
  br i1 %end, label %done, label %wait
wait:
  call void @chan.unlock(ptr %p)
  call i32 @HOST_YIELD()
  br label %try
read:
  %head.ptr = getelementptr i64, ptr %p, i64 3
  %head = load i64, ptr %head.ptr, align 8
  %data = getelementptr i64, ptr %p, i64 6
  %slot = getelementptr i64, ptr %data, i64 %head
  %value = load i64, ptr %slot, align 8
  %next = add i64 %head, 1
  %limit = select i1 %sync, i64 1, i64 %cap
  %offset = urem i64 %next, %limit
  store i64 %offset, ptr %head.ptr, align 8
  %left = sub i64 %count, 1
  %state = select i1 %sync, i64 2, i64 %left
  store i64 %state, ptr %count.ptr, align 8
  %first = insertvalue { i64, i64 } zeroinitializer, i64 %value, 0
  %pair = insertvalue { i64, i64 } %first, i64 1, 1
  br label %done
done:
  %result = phi { i64, i64 } [ zeroinitializer, %empty ], [ %pair, %read ]
  call void @chan.unlock(ptr %p)
  call void @chan.release(ptr %p)
  ret { i64, i64 } %result
}
