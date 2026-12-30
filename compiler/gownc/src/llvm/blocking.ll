define internal ptr @chan.mutex(ptr %p) {
entry:
  %lock = getelementptr i64, ptr %p, i64 1
  ret ptr %lock
}

; For capacity zero, count is a handshake: 0 vacant, 1 offered, 2 received.
; Only the sender that made the offer can reset it after the acknowledgement.
define internal void @chan.send(ptr %p, ptr %value) {
entry:
  %flag = getelementptr i64, ptr %p, i64 5
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %cap.ptr = getelementptr i64, ptr %p, i64 2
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
  %slot = call ptr @chan.slot(ptr %p, i64 %offset)
  call void @chan.transfer(ptr %p, ptr %slot, ptr %value)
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

define internal i64 @chan.receive(ptr %p, ptr %value) {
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
  %slot = call ptr @chan.slot(ptr %p, i64 %head)
  call void @chan.transfer(ptr %p, ptr %value, ptr %slot)
  %next = add i64 %head, 1
  %limit = select i1 %sync, i64 1, i64 %cap
  %offset = urem i64 %next, %limit
  store i64 %offset, ptr %head.ptr, align 8
  %left = sub i64 %count, 1
  %state = select i1 %sync, i64 2, i64 %left
  store i64 %state, ptr %count.ptr, align 8
  br label %done
done:
  %result = phi i64 [ 0, %empty ], [ 1, %read ]
  call void @chan.unlock(ptr %p)
  call void @chan.release(ptr %p)
  ret i64 %result
}
