; Owned token, exclusively borrowed reader, terminal error, split mode,
; pending rune bytes and whether scanning has started.
%scanner = type { %buf, ptr, %error, i64, i64, i1 }

define internal %scanner @gown.bufio.NewScanner(ptr %reader_arg) {
  %result = insertvalue %scanner zeroinitializer, ptr %reader_arg, 1
  ret %scanner %result
}

define internal void @gown.bufio.Scanner.Split(ptr %owner, i64 %mode) {
  %state = load %scanner, ptr %owner, align 8
  %started = extractvalue %scanner %state, 5
  %fresh = xor i1 %started, true
  call void @buf.check(i1 %fresh)
  %result = insertvalue %scanner %state, i64 %mode, 3
  store %scanner %result, ptr %owner, align 8
  ret void
}

define internal i64 @gown.bufio.Scanner.Scan(ptr %owner) {
entry:
  %state = load %scanner, ptr %owner, align 8
  %status = extractvalue %scanner %state, 2
  %cause = extractvalue %error %status, 0
  %pending = extractvalue %scanner %state, 4
  %terminal = icmp ne ptr %cause, null
  %drained = icmp eq i64 %pending, 0
  %done = and i1 %terminal, %drained
  br i1 %done, label %end, label %resume
resume:
  ; A full buffer fails Scan immediately. An explicit retry can still
  ; consume its final token once, with the original error left intact.
  %waiting = icmp eq i64 %pending, -1
  br i1 %waiting, label %retry, label %advance
retry:
  %consumed = insertvalue %scanner %state, i64 0, 4
  store %scanner %consumed, ptr %owner, align 8
  ret i64 1
advance:
  %reader_arg = extractvalue %scanner %state, 1
  %mode = extractvalue %scanner %state, 3
  %old = extractvalue %scanner %state, 0
  call void @buf.drop(%buf %old)
  %result = call { %buf, %error, i64, i64 } @gown.bufio.advance(ptr %reader_arg, i64 %mode, i64 %pending, %error %status)
  %token = extractvalue { %buf, %error, i64, i64 } %result, 0
  %err = extractvalue { %buf, %error, i64, i64 } %result, 1
  %ok = extractvalue { %buf, %error, i64, i64 } %result, 2
  %rest = extractvalue { %buf, %error, i64, i64 } %result, 3
  %a = insertvalue %scanner %state, %buf %token, 0
  %b = insertvalue %scanner %a, %error %err, 2
  %c = insertvalue %scanner %b, i64 %rest, 4
  %d = insertvalue %scanner %c, i1 true, 5
  store %scanner %d, ptr %owner, align 8
  ret i64 %ok
end:
  %last = extractvalue %scanner %state, 0
  call void @buf.drop(%buf %last)
  store %buf zeroinitializer, ptr %owner, align 8
  ret i64 0
}

define internal %buf @gown.bufio.Scanner.Bytes(ptr %owner) {
  %state = load %scanner, ptr %owner, align 8
  %pending = extractvalue %scanner %state, 4
  %waiting = icmp eq i64 %pending, -1
  %data = extractvalue %scanner %state, 0
  %view = select i1 %waiting, %buf zeroinitializer, %buf %data
  ret %buf %view
}

define internal %buf @gown.bufio.Scanner.Text(ptr %owner) {
  %token = call %buf @gown.bufio.Scanner.Bytes(ptr %owner)
  %slot = alloca %buf, align 8
  store %buf %token, ptr %slot, align 8
  %valid = call i64 @gown.bufio.valid(ptr %slot)
  %ok = icmp ne i64 %valid, 0
  call void @buf.check(i1 %ok)
  %copy = call %buf @gown.internal.decodedText(ptr %slot)
  ret %buf %copy
}

define internal %error @gown.bufio.Scanner.Err(ptr %owner) {
  %state = load %scanner, ptr %owner, align 8
  %err = extractvalue %scanner %state, 2
  %cause = extractvalue %error %err, 0
  %eof = icmp eq ptr %cause, @.eof
  %status = select i1 %eof, %error zeroinitializer, %error %err
  ret %error %status
}
