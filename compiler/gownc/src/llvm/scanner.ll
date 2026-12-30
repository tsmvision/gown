; The first member owns the current line. The reader is a checked exclusive
; borrow. A terminal error can arrive with the last byte of a valid line.
%scanner = type { %buf, ptr, %error }

define internal %scanner @gown.bufio.NewScanner(ptr %reader_arg) {
  %result = insertvalue %scanner zeroinitializer, ptr %reader_arg, 1
  ret %scanner %result
}

define internal i64 @gown.bufio.Scanner.Scan(ptr %owner) {
entry:
  %state = load %scanner, ptr %owner, align 8
  %cause = extractvalue %scanner %state, 2, 0
  %done = icmp ne ptr %cause, null
  br i1 %done, label %end, label %advance
advance:
  %reader_arg = extractvalue %scanner %state, 1
  %old = extractvalue %scanner %state, 0
  call void @buf.drop(%buf %old)
  %result = call { %buf, %error, i64 } @gown.bufio.next(ptr %reader_arg)
  %line = extractvalue { %buf, %error, i64 } %result, 0
  %err = extractvalue { %buf, %error, i64 } %result, 1
  %ok = extractvalue { %buf, %error, i64 } %result, 2
  %a = insertvalue %scanner %state, %buf %line, 0
  %b = insertvalue %scanner %a, %error %err, 2
  store %scanner %b, ptr %owner, align 8
  ret i64 %ok
end:
  ret i64 0
}

define internal %buf @gown.bufio.Scanner.Bytes(ptr %owner) {
  %view = load %buf, ptr %owner, align 8
  ret %buf %view
}

define internal %buf @gown.bufio.Scanner.Text(ptr %owner) {
  %copy = call %buf @gown.internal.decodedText(ptr %owner)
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
