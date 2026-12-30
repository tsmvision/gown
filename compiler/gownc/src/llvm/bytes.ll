; A bytes.Buffer owns the same descriptor as []byte. Only the receiver owns it.
define internal %buf @gown.bytes.Buffer.Bytes(ptr %owner) {
entry:
  %view = load %buf, ptr %owner, align 8
  ret %buf %view
}

define internal void @gown.bytes.Buffer.Reset(ptr %owner) {
entry:
  %len = getelementptr %buf, ptr %owner, i32 0, i32 1
  store i64 0, ptr %len, align 8
  ret void
}

define internal void @gown.bytes.Buffer.WriteString(ptr %owner, ptr %text, i64 %n) {
entry:
  %old = load %buf, ptr %owner, align 8
  br label %test
test:
  %current = phi %buf [ %old, %entry ], [ %new, %write ]
  %i = phi i64 [ 0, %entry ], [ %next, %write ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %exit, label %write
write:
  %p = getelementptr i8, ptr %text, i64 %i
  %b = load i8, ptr %p, align 1
  %v = zext i8 %b to i64
  %new = call %buf @buf.append(%buf %current, i64 %v, i64 1)
  %next = add i64 %i, 1
  br label %test
exit:
  store %buf %current, ptr %owner, align 8
  ret void
}
