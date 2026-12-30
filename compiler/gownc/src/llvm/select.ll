; Selection is optional. All communication in a module using select shares
; one lock so testing readiness and committing a choice are indivisible.
; A waiting task owns its descriptor array until it removes its registration.
%choice = type { ptr, ptr, i64, i64 } ; channel, slot, sending, received
%waiter = type { ptr, ptr, i64, i64, ptr } ; next, choices, length, winner, parked task
@choice.guard = internal global i64 0, align 8
@choice.pending = internal global ptr null, align 8
@choice.seed = internal global i64 1, align 8

define internal ptr @chan.mutex(ptr %p) {
entry:
  ret ptr @choice.guard
}

define internal void @choice.init(ptr %cases, i64 %i, ptr %p, ptr %data, i64 %send) {
entry:
  %slot = getelementptr %choice, ptr %cases, i64 %i
  %a = insertvalue %choice zeroinitializer, ptr %p, 0
  %b = insertvalue %choice %a, ptr %data, 1
  %c = insertvalue %choice %b, i64 %send, 2
  store %choice %c, ptr %slot, align 8
  ret void
}

define internal i64 @choice.ok(ptr %cases, i64 %i) {
entry:
  %field = getelementptr %choice, ptr %cases, i64 %i, i32 3
  %ok = load i64, ptr %field, align 8
  ret i64 %ok
}

; Reservoir sampling. The nth eligible case displaces the current choice
; with probability 1/n. The lock serializes this reproducible sequence.
define internal i1 @choice.pick(i64 %n) {
entry:
  %first = icmp eq i64 %n, 1
  br i1 %first, label %accept, label %start
accept:
  ret i1 true
start:
  %neg = sub i64 0, %n
  %threshold = urem i64 %neg, %n
  br label %draw
draw:
  %seed = load i64, ptr @choice.seed, align 8
  %step = mul i64 %seed, 6364136223846793005
  %state = add i64 %step, 1442695040888963407
  store i64 %state, ptr @choice.seed, align 8
  %hi = lshr i64 %state, 32
  %sample = xor i64 %state, %hi
  %retry = icmp ult i64 %sample, %threshold
  br i1 %retry, label %draw, label %choose
choose:
  %r = urem i64 %sample, %n
  %take = icmp eq i64 %r, 0
  ret i1 %take
}

; There can be several opposing cases on the same channel in one select.
define internal i64 @choice.opposite(ptr %cases, i64 %n, ptr %p, i64 %send) {
entry:
  br label %loop
loop:
  %i = phi i64 [ 0, %entry ], [ %next, %step ]
  %seen = phi i64 [ 0, %entry ], [ %count, %step ]
  %best = phi i64 [ -1, %entry ], [ %candidate, %step ]
  %more = icmp ult i64 %i, %n
  br i1 %more, label %test, label %done
test:
  %slot = getelementptr %choice, ptr %cases, i64 %i
  %other = load %choice, ptr %slot, align 8
  %channel = extractvalue %choice %other, 0
  %dir = extractvalue %choice %other, 2
  %same = icmp eq ptr %channel, %p
  %different = icmp ne i64 %dir, %send
  %ready = and i1 %same, %different
  br i1 %ready, label %draw, label %step
draw:
  %number = add i64 %seen, 1
  %take = call i1 @choice.pick(i64 %number)
  %which = select i1 %take, i64 %i, i64 %best
  br label %step
step:
  %count = phi i64 [ %seen, %test ], [ %number, %draw ]
  %candidate = phi i64 [ %best, %test ], [ %which, %draw ]
  %next = add i64 %i, 1
  br label %loop
done:
  ret i64 %best
}

; A request with a nonnegative winner cannot participate again. The task
; running this search has no registration, so a select cannot pair with itself.
define internal i1 @choice.peer(ptr %slot, i1 %commit) {
entry:
  %item = load %choice, ptr %slot, align 8
  %p = extractvalue %choice %item, 0
  %data = extractvalue %choice %item, 1
  %dir = extractvalue %choice %item, 2
  %head = load ptr, ptr @choice.pending, align 8
  br label %loop
loop:
  %w = phi ptr [ %head, %entry ], [ %next, %skip ]
  %end = icmp eq ptr %w, null
  br i1 %end, label %miss, label %check
check:
  %chosen = getelementptr %waiter, ptr %w, i32 0, i32 3
  %state = load i64, ptr %chosen, align 8
  %waiting = icmp eq i64 %state, -1
  br i1 %waiting, label %scan, label %skip
scan:
  %array = getelementptr %waiter, ptr %w, i32 0, i32 1
  %cases = load ptr, ptr %array, align 8
  %length = getelementptr %waiter, ptr %w, i32 0, i32 2
  %n = load i64, ptr %length, align 8
  %i = call i64 @choice.opposite(ptr %cases, i64 %n, ptr %p, i64 %dir)
  %found = icmp ne i64 %i, -1
  br i1 %found, label %hit, label %skip
skip:
  %next = load ptr, ptr %w, align 8
  br label %loop
hit:
  br i1 %commit, label %transfer, label %done
transfer:
  %peer = getelementptr %choice, ptr %cases, i64 %i
  %other.ptr = getelementptr %choice, ptr %peer, i32 0, i32 1
  %other = load ptr, ptr %other.ptr, align 8
  %send = icmp ne i64 %dir, 0
  %src = select i1 %send, ptr %data, ptr %other
  %dst = select i1 %send, ptr %other, ptr %data
  %receiver = select i1 %send, ptr %peer, ptr %slot
  %ok = getelementptr %choice, ptr %receiver, i32 0, i32 3
  call void @chan.transfer(ptr %p, ptr %dst, ptr %src)
  store i64 1, ptr %ok, align 8
  store i64 %i, ptr %chosen, align 8
  ; READY_PEER
  br label %done
done:
  ret i1 true
miss:
  ret i1 false
}

; A closed send participates in the draw but only traps when selected.
define internal i1 @choice.try(ptr %slot, i1 %commit) {
entry:
  %item = load %choice, ptr %slot, align 8
  %p = extractvalue %choice %item, 0
  %nil = icmp eq ptr %p, null
  br i1 %nil, label %miss, label %inspect
inspect:
  call void @time.observe(ptr %p)
  %data = extractvalue %choice %item, 1
  %dir = extractvalue %choice %item, 2
  %send = icmp ne i64 %dir, 0
  %flag = getelementptr i64, ptr %p, i64 5
  %closed = load i64, ptr %flag, align 8
  %end = icmp ne i64 %closed, 0
  %invalid = and i1 %send, %end
  br i1 %invalid, label %late, label %channel
late:
  %probe = xor i1 %commit, true
  call void @buf.check(i1 %probe)
  br label %hit
channel:
  %cap.ptr = getelementptr i64, ptr %p, i64 2
  %cap = load i64, ptr %cap.ptr, align 8
  %sync = icmp eq i64 %cap, 0
  br i1 %sync, label %rendezvous, label %queue
rendezvous:
  br i1 %end, label %hit, label %pair
pair:
  %ready = call i1 @choice.peer(ptr %slot, i1 %commit)
  ret i1 %ready
queue:
  %count.ptr = getelementptr i64, ptr %p, i64 4
  %count = load i64, ptr %count.ptr, align 8
  %space = icmp ult i64 %count, %cap
  %queued = icmp ne i64 %count, 0
  %possible = select i1 %send, i1 %space, i1 %queued
  br i1 %possible, label %available, label %empty
empty:
  ret i1 %end
available:
  br i1 %commit, label %address, label %hit
address:
  %head.ptr = getelementptr i64, ptr %p, i64 3
  %head = load i64, ptr %head.ptr, align 8
  br i1 %send, label %write, label %read
write:
  %tail = add i64 %head, %count
  %offset = urem i64 %tail, %cap
  %out = call ptr @chan.slot(ptr %p, i64 %offset)
  call void @chan.transfer(ptr %p, ptr %out, ptr %data)
  %plus = add i64 %count, 1
  store i64 %plus, ptr %count.ptr, align 8
  ; NOTIFY_WAITERS
  br label %hit
read:
  %in = call ptr @chan.slot(ptr %p, i64 %head)
  call void @chan.transfer(ptr %p, ptr %data, ptr %in)
  %after = add i64 %head, 1
  %index = urem i64 %after, %cap
  store i64 %index, ptr %head.ptr, align 8
  %minus = sub i64 %count, 1
  store i64 %minus, ptr %count.ptr, align 8
  ; NOTIFY_WAITERS
  %ok = getelementptr %choice, ptr %slot, i32 0, i32 3
  store i64 1, ptr %ok, align 8
  br label %hit
hit:
  ret i1 true
miss:
  ret i1 false
}

define internal i64 @choice.choose(ptr %cases, i64 %n) {
entry:
  br label %loop
loop:
  %i = phi i64 [ 0, %entry ], [ %next, %step ]
  %seen = phi i64 [ 0, %entry ], [ %count, %step ]
  %best = phi i64 [ -1, %entry ], [ %candidate, %step ]
  %more = icmp ult i64 %i, %n
  br i1 %more, label %test, label %done
test:
  %slot = getelementptr %choice, ptr %cases, i64 %i
  %ready = call i1 @choice.try(ptr %slot, i1 false)
  br i1 %ready, label %draw, label %step
draw:
  %number = add i64 %seen, 1
  %take = call i1 @choice.pick(i64 %number)
  %which = select i1 %take, i64 %i, i64 %best
  br label %step
step:
  %count = phi i64 [ %seen, %test ], [ %number, %draw ]
  %candidate = phi i64 [ %best, %test ], [ %which, %draw ]
  %next = add i64 %i, 1
  br label %loop
done:
  ret i64 %best
}

define internal void @choice.unlink(ptr %w) {
entry:
  br label %loop
loop:
  %link = phi ptr [ @choice.pending, %entry ], [ %current, %loop ]
  %current = load ptr, ptr %link, align 8
  %found = icmp eq ptr %current, %w
  br i1 %found, label %remove, label %loop
remove:
  %next = load ptr, ptr %w, align 8
  store ptr %next, ptr %link, align 8
  ret void
}

; A blocked task publishes one request for all of its cases. After a yield
; it must unregister before scanning again. Only the winner can consume an
; owner. Drop handles outside the lock, since cleanup may itself communicate.
define internal i64 @choice.run(ptr %cases, i64 %n, i1 %default) {
entry:
  %w = alloca %waiter, align 8
  %winner = getelementptr %waiter, ptr %w, i32 0, i32 3
  %a = insertvalue %waiter zeroinitializer, ptr %cases, 1
  %b = insertvalue %waiter %a, i64 %n, 2
  %init = insertvalue %waiter %b, i64 -1, 3
  call void @chan.lock(ptr @choice.guard)
  br label %attempt
attempt:
  %pick = call i64 @choice.choose(ptr %cases, i64 %n)
  %none = icmp eq i64 %pick, -1
  br i1 %none, label %empty, label %commit
empty:
  br i1 %default, label %unlock, label %park
park:
  %head = load ptr, ptr @choice.pending, align 8
  %request = insertvalue %waiter %init, ptr %head, 0
  store %waiter %request, ptr %w, align 8
  store ptr %w, ptr @choice.pending, align 8
  ; PREPARE_WAIT
  call void @chan.unlock(ptr @choice.guard)
  ; WAIT_FOR_PEER
  call void @chan.lock(ptr @choice.guard)
  call void @choice.unlink(ptr %w)
  %completed = load i64, ptr %winner, align 8
  %waiting = icmp eq i64 %completed, -1
  br i1 %waiting, label %attempt, label %unlock
commit:
  %selected = getelementptr %choice, ptr %cases, i64 %pick
  %ready = call i1 @choice.try(ptr %selected, i1 true)
  call void @buf.check(i1 %ready)
  br label %unlock
unlock:
  %result = phi i64 [ -1, %empty ], [ %completed, %park ], [ %pick, %commit ]
  call void @chan.unlock(ptr @choice.guard)
  br label %each
each:
  %i = phi i64 [ 0, %unlock ], [ %next, %release ]
  %more = icmp ult i64 %i, %n
  br i1 %more, label %release, label %done
release:
  %slot = getelementptr %choice, ptr %cases, i64 %i
  %p = load ptr, ptr %slot, align 8
  call void @chan.release(ptr %p)
  %next = add i64 %i, 1
  br label %each
done:
  ret i64 %result
}

; Direct calls in the same module must also see registered selections.
define internal void @chan.send(ptr %p, ptr %data) {
entry:
  %item = alloca %choice, align 8
  call void @choice.init(ptr %item, i64 0, ptr %p, ptr %data, i64 1)
  call i64 @choice.run(ptr %item, i64 1, i1 false)
  ret void
}

define internal i64 @chan.receive(ptr %p, ptr %data) {
entry:
  %item = alloca %choice, align 8
  call void @choice.init(ptr %item, i64 0, ptr %p, ptr %data, i64 0)
  call i64 @choice.run(ptr %item, i64 1, i1 false)
  %ok = call i64 @choice.ok(ptr %item, i64 0)
  ret i64 %ok
}
