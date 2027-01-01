; Owned read buffer, exclusive reader loan, terminal error, split mode,
; size limit, started flag, unread interval and current token bounds.
%scanner = type { %buf, ptr, %error, i64, i64, i1, i64, i64, i64, i64 }
@.scanner.replacement = private constant [3 x i8] c"\EF\BF\BD"

define internal %scanner @gown.bufio.NewScanner(ptr %reader_arg) {
  %limit = call i64 @gown.bufio.defaultSize()
  %a = insertvalue %scanner zeroinitializer, ptr %reader_arg, 1
  %result = insertvalue %scanner %a, i64 %limit, 4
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

define internal void @gown.bufio.Scanner.Buffer(ptr %owner, %buf %storage, i64 %limit) {
  %state = load %scanner, ptr %owner, align 8
  %started = extractvalue %scanner %state, 5
  %fresh = xor i1 %started, true
  call void @buf.check(i1 %fresh)
  %old = extractvalue %scanner %state, 0
  call void @buf.drop(%buf %old)
  %capacity = extractvalue %buf %storage, 2
  %full = insertvalue %buf %storage, i64 %capacity, 1
  %a = insertvalue %scanner %state, %buf %full, 0
  %b = insertvalue %scanner %a, i64 %limit, 4
  store %scanner %b, ptr %owner, align 8
  ret void
}

define internal i64 @gown.bufio.Scanner.Scan(ptr %owner) {
  %state = load %scanner, ptr %owner, align 8
  %storage = extractvalue %scanner %state, 0
  %reader_arg = extractvalue %scanner %state, 1
  %status = extractvalue %scanner %state, 2
  %mode = extractvalue %scanner %state, 3
  %limit = extractvalue %scanner %state, 4
  %lo = extractvalue %scanner %state, 6
  %hi = extractvalue %scanner %state, 7
  %result = call { %buf, i64, i64, i64, i64, %error, i64 } @gown.bufio.advance(ptr %reader_arg, %buf %storage, i64 %lo, i64 %hi, i64 %mode, i64 %limit, %error %status)
  %data = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 0
  %start = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 1
  %end = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 2
  %offset = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 3
  %size = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 4
  %err = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 5
  %ok = extractvalue { %buf, i64, i64, i64, i64, %error, i64 } %result, 6
  %s0 = insertvalue %scanner %state, i1 true, 5
  %s1 = insertvalue %scanner %s0, %buf %data, 0
  %s2 = insertvalue %scanner %s1, i64 %start, 6
  %s3 = insertvalue %scanner %s2, i64 %end, 7
  %s4 = insertvalue %scanner %s3, i64 %offset, 8
  %s5 = insertvalue %scanner %s4, i64 %size, 9
  %s6 = insertvalue %scanner %s5, %error %err, 2
  store %scanner %s6, ptr %owner, align 8
  ret i64 %ok
}

define internal %buf @gown.bufio.Scanner.Bytes(ptr %owner) {
  %state = load %scanner, ptr %owner, align 8
  %offset = extractvalue %scanner %state, 8
  %size = extractvalue %scanner %state, 9
  %bad = icmp slt i64 %offset, 0
  br i1 %bad, label %replacement, label %view
replacement:
  ret %buf { ptr @.scanner.replacement, i64 3, i64 3 }
view:
  %end = add i64 %offset, %size
  %token = call %buf @buf.slice(ptr %owner, i64 %offset, i64 %end, i64 1)
  ret %buf %token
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
