; A nonmoving local borrows its writer until its last use. The right column
; lives inline. Its temporary slice descriptor must never acquire ownership.
%hex.dumper = type { ptr, i64, [18 x i8], %error, i1 }

define internal %hex.dumper @gown.hex.Dumper(ptr %writer) {
  %d = insertvalue %hex.dumper zeroinitializer, ptr %writer, 0
  ret %hex.dumper %d
}

define internal void @hex.column(ptr %d, ptr %view) {
  %column = getelementptr %hex.dumper, ptr %d, i32 0, i32 2
  %p = insertvalue %buf { ptr null, i64 18, i64 18 }, ptr %column, 0
  store %buf %p, ptr %view, align 8
  ret void
}

define internal { i64, %error } @gown.hex.dumper.Write(ptr %d, ptr %data) {
entry:
  %status = getelementptr %hex.dumper, ptr %d, i32 0, i32 3
  %previous = load %error, ptr %status, align 8
  %cause = extractvalue %error %previous, 0
  %failed = icmp ne ptr %cause, null
  br i1 %failed, label %fail, label %check
check:
  %done = getelementptr %hex.dumper, ptr %d, i32 0, i32 4
  %closed = load i1, ptr %done
  br i1 %closed, label %stop, label %write
stop:
  %late = call %error @gown.hex.closedDumper()
  br label %fail
fail:
  %err = phi %error [ %previous, %entry ], [ %late, %stop ]
  %empty = insertvalue { i64, %error } zeroinitializer, %error %err, 1
  ret { i64, %error } %empty
write:
  %chars = alloca %buf, align 8
  call void @hex.column(ptr %d, ptr %chars)
  %writer = load ptr, ptr %d, align 8
  %offset = getelementptr %hex.dumper, ptr %d, i32 0, i32 1
  %start = load i64, ptr %offset, align 8
  %result = call { i64, %error } @gown.hex.dumpWrite(ptr %writer, ptr %chars, i64 %start, ptr %data)
  %n = extractvalue { i64, %error } %result, 0
  %new = add i64 %start, %n
  %low = and i64 %new, 4294967295
  store i64 %low, ptr %offset, align 8
  %problem = extractvalue { i64, %error } %result, 1
  store %error %problem, ptr %status, align 8
  ret { i64, %error } %result
}

define internal %error @gown.hex.dumper.Close(ptr %d) {
entry:
  %status = getelementptr %hex.dumper, ptr %d, i32 0, i32 3
  %previous = load %error, ptr %status, align 8
  %cause = extractvalue %error %previous, 0
  %failed = icmp ne ptr %cause, null
  %done = getelementptr %hex.dumper, ptr %d, i32 0, i32 4
  %closed = load i1, ptr %done
  %stop = or i1 %closed, %failed
  br i1 %stop, label %end, label %flush
end:
  ret %error %previous
flush:
  store i1 true, ptr %done
  %chars = alloca %buf, align 8
  call void @hex.column(ptr %d, ptr %chars)
  %writer = load ptr, ptr %d, align 8
  %offset = getelementptr %hex.dumper, ptr %d, i32 0, i32 1
  %start = load i64, ptr %offset, align 8
  %result = call %error @gown.hex.dumpClose(ptr %writer, ptr %chars, i64 %start)
  store %error %result, ptr %status, align 8
  ret %error %result
}
