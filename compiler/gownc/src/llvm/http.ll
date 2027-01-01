; All routes store a static pattern and a checked handler. The compiler
; reserves slash-prefixed patterns for file routes with one extra pair.
; Status, Content-Type, body, network dispatch, failed limit and owned Location.
%http.writer = type { i64, %buf, %buf, i1, i1, %buf }

define internal i1 @http.fits(ptr %writer, i64 %used, i64 %extra, i64 %bound) {
  %limited = getelementptr %http.writer, ptr %writer, i32 0, i32 3
  %network = load i1, ptr %limited
  %room = sub i64 %bound, %used
  %too_much = icmp ugt i64 %extra, %room
  %stop = and i1 %network, %too_much
  %flag = getelementptr %http.writer, ptr %writer, i32 0, i32 4
  %prior = load i1, ptr %flag
  %failed = or i1 %prior, %stop
  store i1 %failed, ptr %flag
  %fits = xor i1 %failed, true
  ret i1 %fits
}
@.http.limit = private constant [20 x i8] c"HTTP response limit\00"
; Path parameter views and borrowed pointers to the method and path.
%http.request = type { %buf, %buf, ptr, ptr, ptr, ptr }

define internal %buf @gown.http.NewServeMux() {
  ret %buf zeroinitializer
}

define internal void @gown.http.ServeMux.HandleFunc(ptr %mux, ptr %pattern, ptr %handler) {
  call void @http.pushPair(ptr %mux, ptr %pattern, ptr %handler)
  ret void
}

define internal void @http.pushPair(ptr %mux, ptr %first, ptr %second) {
  %old = load %buf, ptr %mux, align 8
  %size = extractvalue %buf %old, 1
  %a = call %buf @buf.append(%buf %old, i64 0, i64 8)
  %b = call %buf @buf.append(%buf %a, i64 0, i64 8)
  %base = extractvalue %buf %b, 0
  %slot = getelementptr ptr, ptr %base, i64 %size
  %next = getelementptr ptr, ptr %slot, i64 1
  store ptr %first, ptr %slot, align 8
  store ptr %second, ptr %next, align 8
  store %buf %b, ptr %mux, align 8
  ret void
}

; The caller's strings survive dispatch. These ranges never leave its frame.
define internal %buf @http.range(ptr %owner, i64 %offset, i64 %length) {
  %base = call ptr @string.data(ptr %owner)
  %p = getelementptr i8, ptr %base, i64 %offset
  %a = insertvalue %buf zeroinitializer, ptr %p, 0
  %b = insertvalue %buf %a, i64 %length, 1
  ret %buf %b
}

define internal %buf @gown.http.Request.PathValue(ptr %request, ptr %key) {
entry:
  %same = call i64 @gown.string.equal(ptr %request, ptr %key)
  %found = icmp ne i64 %same, 0
  br i1 %found, label %copy, label %missing
copy:
  %value = getelementptr %http.request, ptr %request, i32 0, i32 1
  %owned = call %buf @gown.internal.decodedText(ptr %value)
  ret %buf %owned
missing:
  ret %buf zeroinitializer
}

define internal ptr @gown.http.ResponseWriter.Header(ptr %writer) {
  ret ptr %writer
}

; Only the Content-Type literal is admitted by this recorder's signature.
define internal void @gown.http.Header.Set(ptr %writer, ptr %key, ptr %value) {
entry:
  %status = load i64, ptr %writer, align 8
  %mutable = icmp eq i64 %status, 0
  br i1 %mutable, label %size, label %done
size:
  %header = load %buf, ptr %value, align 8
  %len = extractvalue %buf %header, 1
  %ok = call i1 @http.fits(ptr %writer, i64 0, i64 %len, i64 256)
  br i1 %ok, label %set, label %done
set:
  %field = getelementptr %http.writer, ptr %writer, i32 0, i32 1
  %old = load %buf, ptr %field, align 8
  %new = call %buf @gown.internal.decodedText(ptr %value)
  call void @buf.drop(%buf %old)
  store %buf %new, ptr %field, align 8
  br label %done
done:
  ret void
}

define internal void @gown.http.ResponseWriter.WriteHeader(ptr %writer, i64 %status) {
entry:
  %old = load i64, ptr %writer, align 8
  %first = icmp eq i64 %old, 0
  br i1 %first, label %set, label %done
set:
  %delta = sub i64 %status, 100
  %valid = icmp ult i64 %delta, 500
  call void @buf.check(i1 %valid)
  store i64 %status, ptr %writer, align 8
  br label %done
done:
  ret void
}

define internal { i64, %error } @gown.http.writeString(ptr %writer, ptr %text) {
entry:
  call void @gown.http.ResponseWriter.WriteHeader(ptr %writer, i64 200)
  %field = getelementptr %http.writer, ptr %writer, i32 0, i32 2
  %old = load %buf, ptr %field, align 8
  %s = load %buf, ptr %text, align 8
  %data = extractvalue %buf %s, 0
  %len = extractvalue %buf %s, 1
  %prior = extractvalue %buf %old, 1
  %ok = call i1 @http.fits(ptr %writer, i64 %prior, i64 %len, i64 65536)
  br i1 %ok, label %test, label %fail
fail:
  ret { i64, %error } { i64 0, %error { ptr @.http.limit, ptr null, i64 0 } }
test:
  %current = phi %buf [ %old, %entry ], [ %new, %write ]
  %i = phi i64 [ 0, %entry ], [ %next, %write ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %finish, label %write
write:
  %p = getelementptr i8, ptr %data, i64 %i
  %b = load i8, ptr %p, align 1
  %v = zext i8 %b to i64
  %new = call %buf @buf.append(%buf %current, i64 %v, i64 1)
  %next = add i64 %i, 1
  br label %test
finish:
  store %buf %current, ptr %field, align 8
  %result = insertvalue { i64, %error } zeroinitializer, i64 %len, 0
  ret { i64, %error } %result
}

define internal void @gown.http.Redirect(ptr %writer, ptr %request, ptr %target, i64 %code) {
entry:
  %mslot = getelementptr %http.request, ptr %request, i32 0, i32 2
  %pslot = getelementptr %http.request, ptr %request, i32 0, i32 3
  %method = load ptr, ptr %mslot
  %path = load ptr, ptr %pslot
  %pair = call { %buf, %buf } @gown.http.redirect(ptr %method, ptr %path, ptr %target, i64 %code)
  %location = extractvalue { %buf, %buf } %pair, 0
  %note = extractvalue { %buf, %buf } %pair, 1
  %status = load i64, ptr %writer, align 8
  %first = icmp eq i64 %status, 0
  br i1 %first, label %size, label %discard
size:
  %length = extractvalue %buf %location, 1
  %ok = call i1 @http.fits(ptr %writer, i64 0, i64 %length, i64 2048)
  br i1 %ok, label %keep, label %discard
keep:
  %field = getelementptr %http.writer, ptr %writer, i32 0, i32 5
  store %buf %location, ptr %field, align 8
  br label %write
discard:
  call void @buf.drop(%buf %location)
  br label %write
write:
  call void @gown.http.ResponseWriter.WriteHeader(ptr %writer, i64 %code)
  %text = alloca %buf, align 8
  store %buf %note, ptr %text, align 8
  call { i64, %error } @gown.http.writeString(ptr %writer, ptr %text)
  call void @buf.drop(%buf %note)
  ret void
}

; The public recorder returns three fields. It owns the unused Location.
define internal { i64, %buf, %buf } @gown.httptest.Serve(ptr %mux, ptr %method, ptr %path) {
  %response = call { i64, %buf, %buf, %buf } @http.serve(ptr %mux, ptr %method, ptr %path, i1 false)
  %status = extractvalue { i64, %buf, %buf, %buf } %response, 0
  %kind = extractvalue { i64, %buf, %buf, %buf } %response, 1
  %body = extractvalue { i64, %buf, %buf, %buf } %response, 2
  %location = extractvalue { i64, %buf, %buf, %buf } %response, 3
  call void @buf.drop(%buf %location)
  %a = insertvalue { i64, %buf, %buf } zeroinitializer, i64 %status, 0
  %b = insertvalue { i64, %buf, %buf } %a, %buf %kind, 1
  %c = insertvalue { i64, %buf, %buf } %b, %buf %body, 2
  ret { i64, %buf, %buf } %c
}

define internal { i64, %buf, %buf, %buf } @http.serve(ptr %mux, ptr %method, ptr %path, i1 %network) {
entry:
  %writer = alloca %http.writer, align 8
  %request = alloca %http.request, align 8
  %routes = load %buf, ptr %mux, align 8
  %base = extractvalue %buf %routes, 0
  %length = extractvalue %buf %routes, 1
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %match ]
  %done = icmp eq i64 %i, %length
  br i1 %done, label %miss, label %match
match:
  %slot = getelementptr ptr, ptr %base, i64 %i
  %pattern = load ptr, ptr %slot, align 8
  ; All admitted patterns are nonempty. Inspect the tag even on a miss.
  %data = call ptr @string.data(ptr %pattern)
  %first = load i8, ptr %data, align 1
  %mounted = icmp eq i8 %first, 47
  %stride = select i1 %mounted, i64 4, i64 2
  %next = add i64 %i, %stride
  %ranges = call { i64, i64, i64, i64 } @gown.http.matchRoute(ptr %pattern, ptr %method, ptr %path)
  %key = extractvalue { i64, i64, i64, i64 } %ranges, 0
  %found = icmp sge i64 %key, 0
  br i1 %found, label %serve, label %test
serve:
  %size = extractvalue { i64, i64, i64, i64 } %ranges, 1
  %start = extractvalue { i64, i64, i64, i64 } %ranges, 2
  %count = extractvalue { i64, i64, i64, i64 } %ranges, 3
  %name = call %buf @http.range(ptr %pattern, i64 %key, i64 %size)
  %value = call %buf @http.range(ptr %path, i64 %start, i64 %count)
  %a = insertvalue %http.request zeroinitializer, %buf %name, 0
  %b = insertvalue %http.request %a, %buf %value, 1
  %c = insertvalue %http.request %b, ptr %method, 2
  %d = insertvalue %http.request %c, ptr %path, 3
  br i1 %mounted, label %files, label %dispatch
files:
  %prefix = getelementptr ptr, ptr %slot, i64 2
  %dir = getelementptr ptr, ptr %slot, i64 3
  %strip = load ptr, ptr %prefix, align 8
  %root = load ptr, ptr %dir, align 8
  %e = insertvalue %http.request %d, ptr %strip, 4
  %f = insertvalue %http.request %e, ptr %root, 5
  br label %dispatch
dispatch:
  %req = phi %http.request [ %d, %serve ], [ %f, %files ]
  store %http.request %req, ptr %request, align 8
  %blank = insertvalue %http.writer zeroinitializer, i1 %network, 3
  store %http.writer %blank, ptr %writer, align 8
  %addr = getelementptr ptr, ptr %slot, i64 1
  %handler = load ptr, ptr %addr, align 8
  call void %handler(ptr %writer, ptr %request)
  call void @gown.http.ResponseWriter.WriteHeader(ptr %writer, i64 200)
  %response = load %http.writer, ptr %writer, align 8
  %status = extractvalue %http.writer %response, 0
  %content = extractvalue %http.writer %response, 1
  %bytes = extractvalue %http.writer %response, 2
  %location = extractvalue %http.writer %response, 5
  %failed = extractvalue %http.writer %response, 4
  br i1 %failed, label %fail, label %respond
fail:
  call void @buf.drop(%buf %location)
  call void @buf.drop(%buf %content)
  call void @buf.drop(%buf %bytes)
  ret { i64, %buf, %buf, %buf } { i64 500, %buf zeroinitializer, %buf zeroinitializer, %buf zeroinitializer }
respond:
  %field = getelementptr %http.writer, ptr %writer, i32 0, i32 2
  %body = call %buf @gown.internal.decodedText(ptr %field)
  call void @buf.drop(%buf %bytes)
  %r1 = insertvalue { i64, %buf, %buf, %buf } zeroinitializer, i64 %status, 0
  %r2 = insertvalue { i64, %buf, %buf, %buf } %r1, %buf %content, 1
  %r3 = insertvalue { i64, %buf, %buf, %buf } %r2, %buf %body, 2
  %r4 = insertvalue { i64, %buf, %buf, %buf } %r3, %buf %location, 3
  ret { i64, %buf, %buf, %buf } %r4
miss:
  ret { i64, %buf, %buf, %buf } { i64 404, %buf zeroinitializer, %buf zeroinitializer, %buf zeroinitializer }
}
