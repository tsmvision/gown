; Socket owners contain an encoded descriptor and two absolute deadlines.
; C receives only pointers and fixed-width integers across the host ABI.
declare ptr @gown_net_open(ptr, ptr, ptr, ptr, i32)
declare ptr @gown_net_accept(ptr, ptr, ptr)
declare ptr @gown_net_io(ptr, ptr, i32, ptr, ptr)
declare ptr @gown_net_close(i64)
declare i64 @gown_net_addr(ptr, ptr)
@.socket.inactive = private constant [20 x i8] c"inactive TCP handle\00"

define ptr @gown_net_eof() {
  ret ptr @.eof
}

HOST_PAUSE

define ptr @gown_net_check(ptr %ctx, i64 %deadline) {
entry:
  %present = icmp ne ptr %ctx, null
  br i1 %present, label %observe, label %time
observe:
  %status = call %error @gown.context.Context.Err(ptr %ctx)
  %cause = extractvalue %error %status, 0
  %canceled = icmp ne ptr %cause, null
  br i1 %canceled, label %stop, label %time
stop:
  ret ptr %cause
time:
  %armed = icmp ne i64 %deadline, 0
  br i1 %armed, label %check, label %ready
check:
  %now = call i64 @clock.now()
  %expired = icmp sge i64 %now, %deadline
  %reason = select i1 %expired, ptr @.context.deadline, ptr null
  ret ptr %reason
ready:
  ret ptr null
}

define internal { %socket, %error } @net.open(ptr %network, ptr %addr, ptr %ctx, i32 %server) {
  %slot = alloca %socket, align 8
  store %socket zeroinitializer, ptr %slot, align 8
  %errorptr = call ptr @gown_net_open(ptr %slot, ptr %network, ptr %addr, ptr %ctx, i32 %server)
  %s = load %socket, ptr %slot, align 8
  %a = insertvalue { %socket, %error } zeroinitializer, %socket %s, 0
  %r = insertvalue { %socket, %error } %a, ptr %errorptr, 1, 0
  ret { %socket, %error } %r
}

define internal { %socket, %error } @gown.net.Listen(ptr %network, ptr %addr) {
  %r = call { %socket, %error } @net.open(ptr %network, ptr %addr, ptr null, i32 1)
  ret { %socket, %error } %r
}

define internal { %socket, %error } @gown.net.Dial(ptr %network, ptr %addr) {
  %r = call { %socket, %error } @net.open(ptr %network, ptr %addr, ptr null, i32 0)
  ret { %socket, %error } %r
}

define internal { %socket, %error } @gown.net.DialContext(ptr %ctx, ptr %network, ptr %addr) {
  %r = call { %socket, %error } @net.open(ptr %network, ptr %addr, ptr %ctx, i32 0)
  ret { %socket, %error } %r
}

define internal %buf @gown.net.Listener.Addr(ptr %owner) {
  %storage = alloca [32 x i8], align 1
  %size = call i64 @gown_net_addr(ptr %owner, ptr %storage)
  %addr = call %buf @string.own(ptr %storage, i64 %size)
  ret %buf %addr
}

define internal { %socket, %error } @gown.net.Listener.AcceptContext(ptr %owner, ptr %ctx) {
  %slot = alloca %socket, align 8
  store %socket zeroinitializer, ptr %slot, align 8
  %ep = call ptr @gown_net_accept(ptr %slot, ptr %owner, ptr %ctx)
  %s = load %socket, ptr %slot, align 8
  %a = insertvalue { %socket, %error } zeroinitializer, %socket %s, 0
  %r = insertvalue { %socket, %error } %a, ptr %ep, 1, 0
  ret { %socket, %error } %r
}

define internal { %socket, %error } @gown.net.Listener.Accept(ptr %owner) {
  %r = call { %socket, %error } @gown.net.Listener.AcceptContext(ptr %owner, ptr null)
  ret { %socket, %error } %r
}

define internal { i64, %error } @net.io(ptr %owner, ptr %bufaddr, i32 %writing, ptr %ctx) {
  %count = alloca i64, align 8
  %ep = call ptr @gown_net_io(ptr %owner, ptr %bufaddr, i32 %writing, ptr %ctx, ptr %count)
  %n = load i64, ptr %count, align 8
  %a = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  %r = insertvalue { i64, %error } %a, ptr %ep, 1, 0
  ret { i64, %error } %r
}

define internal %error @gown.net.Conn.Close(%socket %s) {
  %fd = extractvalue %socket %s, 0
  %ep = call ptr @gown_net_close(i64 %fd)
  %err = insertvalue %error zeroinitializer, ptr %ep, 0
  ret %error %err
}

define internal %error @gown.net.Listener.Close(%socket %s) {
  %r = call %error @gown.net.Conn.Close(%socket %s)
  ret %error %r
}

; Project calendar deadlines onto the monotonic clock once at registration.
; A zero Time clears a deadline. A deadline at tick zero expires immediately.
define internal i64 @net.ticks(%instant %stamp) {
entry:
  %sec = extractvalue %instant %stamp, 0
  %ns = extractvalue %instant %stamp, 1
  %bits = or i64 %sec, %ns
  %clear = icmp eq i64 %bits, 0
  br i1 %clear, label %none, label %test
none:
  ret i64 0
test:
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
  %result = phi i64 [ %mono, %test ], [ %projected, %project ]
  %empty = icmp eq i64 %result, 0
  %deadline = select i1 %empty, i64 -1, i64 %result
  ret i64 %deadline
}

define internal %error @net.deadline(ptr %owner, %instant %stamp, i1 %read, i1 %write) {
  %fd = load i64, ptr %owner, align 8
  %bad = icmp eq i64 %fd, 0
  br i1 %bad, label %fail, label %set
fail:
  ret %error { ptr @.socket.inactive, ptr null, i64 0 }
set:
  %at = call i64 @net.ticks(%instant %stamp)
  %rp = getelementptr %socket, ptr %owner, i32 0, i32 1
  %wp = getelementptr %socket, ptr %owner, i32 0, i32 2
  %r = load i64, ptr %rp, align 8
  %w = load i64, ptr %wp, align 8
  %next.r = select i1 %read, i64 %at, i64 %r
  %next.w = select i1 %write, i64 %at, i64 %w
  store i64 %next.r, ptr %rp, align 8
  store i64 %next.w, ptr %wp, align 8
  ret %error zeroinitializer
}

define internal { i64, %error } @gown.net.Conn.Read(ptr %owner, ptr %p) {
  %r = call { i64, %error } @net.io(ptr %owner, ptr %p, i32 0, ptr null)
  ret { i64, %error } %r
}

define internal { i64, %error } @gown.net.Conn.ReadContext(ptr %owner, ptr %ctx, ptr %p) {
  %r = call { i64, %error } @net.io(ptr %owner, ptr %p, i32 0, ptr %ctx)
  ret { i64, %error } %r
}

define internal { i64, %error } @gown.net.Conn.Write(ptr %owner, ptr %p) {
  %r = call { i64, %error } @net.io(ptr %owner, ptr %p, i32 1, ptr null)
  ret { i64, %error } %r
}

define internal { i64, %error } @gown.net.Conn.WriteContext(ptr %owner, ptr %ctx, ptr %p) {
  %r = call { i64, %error } @net.io(ptr %owner, ptr %p, i32 1, ptr %ctx)
  ret { i64, %error } %r
}

define internal %error @gown.net.Listener.SetDeadline(ptr %owner, %instant %stamp) {
  %err = call %error @net.deadline(ptr %owner, %instant %stamp, i1 1, i1 0)
  ret %error %err
}

define internal %error @gown.net.Conn.SetDeadline(ptr %owner, %instant %stamp) {
  %err = call %error @net.deadline(ptr %owner, %instant %stamp, i1 1, i1 1)
  ret %error %err
}

define internal %error @gown.net.Conn.SetReadDeadline(ptr %owner, %instant %stamp) {
  %err = call %error @net.deadline(ptr %owner, %instant %stamp, i1 1, i1 0)
  ret %error %err
}

define internal %error @gown.net.Conn.SetWriteDeadline(ptr %owner, %instant %stamp) {
  %err = call %error @net.deadline(ptr %owner, %instant %stamp, i1 0, i1 1)
  ret %error %err
}
