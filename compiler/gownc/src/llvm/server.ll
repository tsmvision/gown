; A server is a shared handle whose one private slot owns the immutable
; mux, accept context, state (0 unused, 1 running, 2 ended) and active count.
%http.state = type { %buf, ptr, i64, i64 }
@.http.closed = private constant [19 x i8] c"HTTP server closed\00"
@.http.nil = private constant [21 x i8] c"inactive HTTP server\00"

define internal void @http.release(ptr %state) {
  %routes = load %buf, ptr %state, align 8
  %slot = getelementptr %http.state, ptr %state, i32 0, i32 1
  %ctx = load ptr, ptr %slot, align 8
  call void @buf.drop(%buf %routes)
  call void @chan.release(ptr %ctx)
  ret void
}

define internal ptr @gown.http.NewServer(%buf %mux) {
  %handle = call ptr @chan.make(i64 1, i64 6, ptr @http.release)
  %count = getelementptr i64, ptr %handle, i64 4
  store i64 1, ptr %count, align 8
  %state = call ptr @chan.slot(ptr %handle, i64 0)
  store %buf %mux, ptr %state, align 8
  %ctx = call ptr @time.create(ptr null, i64 9223372036854775807, i64 0)
  %slot = getelementptr %http.state, ptr %state, i32 0, i32 1
  store ptr %ctx, ptr %slot, align 8
  ret ptr %handle
}

define internal ptr @http.stateOf(ptr %owner) {
entry:
  %h = load ptr, ptr %owner, align 8
  %nil = icmp eq ptr %h, null
  br i1 %nil, label %none, label %get
none:
  ret ptr null
get:
  %state = call ptr @chan.slot(ptr %h, i64 0)
  ret ptr %state
}

define internal { ptr, %error } @gown.http.start(ptr %owner) {
entry:
  %state = call ptr @http.stateOf(ptr %owner)
  %nil = icmp eq ptr %state, null
  br i1 %nil, label %none, label %claim
none:
  ret { ptr, %error } { ptr null, %error { ptr @.http.nil, ptr null, i64 0 } }
claim:
  %flag = getelementptr %http.state, ptr %state, i32 0, i32 2
  %claimed = cmpxchg ptr %flag, i64 0, i64 1 acq_rel acquire
  %ok = extractvalue { i64, i1 } %claimed, 1
  br i1 %ok, label %ready, label %closed
closed:
  ret { ptr, %error } { ptr null, %error { ptr @.http.closed, ptr null, i64 0 } }
ready:
  %slot = getelementptr %http.state, ptr %state, i32 0, i32 1
  %ctx = load ptr, ptr %slot, align 8
  %copy = call ptr @chan.retain(ptr %ctx)
  %r = insertvalue { ptr, %error } zeroinitializer, ptr %copy, 0
  ret { ptr, %error } %r
}

define internal %error @gown.http.stop(ptr %owner) {
entry:
  %state = call ptr @http.stateOf(ptr %owner)
  %nil = icmp eq ptr %state, null
  br i1 %nil, label %none, label %stop
none:
  ret %error { ptr @.http.nil, ptr null, i64 0 }
stop:
  %flag = getelementptr %http.state, ptr %state, i32 0, i32 2
  %unused = cmpxchg ptr %flag, i64 0, i64 2 acq_rel acquire
  %slot = getelementptr %http.state, ptr %state, i32 0, i32 1
  call void @gown.context.cancel(ptr %slot)
  ret %error zeroinitializer
}

define internal void @gown.http.finish(ptr %owner) {
  %state = call ptr @http.stateOf(ptr %owner)
  %flag = getelementptr %http.state, ptr %state, i32 0, i32 2
  store atomic i64 2, ptr %flag release, align 8
  ret void
}

define internal i64 @gown.http.ended(ptr %owner) {
  %state = call ptr @http.stateOf(ptr %owner)
  %flag = getelementptr %http.state, ptr %state, i32 0, i32 2
  %value = load atomic i64, ptr %flag acquire, align 8
  ret i64 %value
}

define internal i64 @gown.http.count(ptr %owner, i64 %delta) {
entry:
  %state = call ptr @http.stateOf(ptr %owner)
  %nil = icmp eq ptr %state, null
  br i1 %nil, label %none, label %get
none:
  ret i64 0
get:
  %slot = getelementptr %http.state, ptr %state, i32 0, i32 3
  %n = atomicrmw add ptr %slot, i64 %delta acq_rel
  ret i64 %n
}

define internal i64 @gown.http.Server.Active(ptr %owner) {
  %n = call i64 @gown.http.count(ptr %owner, i64 0)
  ret i64 %n
}

define internal { i64, %buf, %buf, %buf } @gown.http.dispatch(ptr %owner, ptr %method, ptr %path) {
  %mux = call ptr @http.stateOf(ptr %owner)
  %r = call { i64, %buf, %buf, %buf } @http.serve(ptr %mux, ptr %method, ptr %path, i1 true)
  ret { i64, %buf, %buf, %buf } %r
}
