; The writer owns one buffer and borrows its sink. Flush is explicit.
%bufio.writer = type { %buf, ptr, i64, %error }

define internal %bufio.writer @gown.bufio.NewWriterSize(ptr %out, i64 %requested) {
  %positive = icmp sgt i64 %requested, 0
  %size = select i1 %positive, i64 %requested, i64 4096
  %data = call %buf @buf.make(i64 %size, i64 %size, i64 1)
  %a = insertvalue %bufio.writer zeroinitializer, %buf %data, 0
  %writer = insertvalue %bufio.writer %a, ptr %out, 1
  ret %bufio.writer %writer
}

define internal %bufio.writer @gown.bufio.NewWriter(ptr %out) {
  %writer = call %bufio.writer @gown.bufio.NewWriterSize(ptr %out, i64 4096)
  ret %bufio.writer %writer
}

define internal i64 @gown.bufio.Writer.Size(ptr %owner) {
  %data = load %buf, ptr %owner, align 8
  %n = extractvalue %buf %data, 1
  ret i64 %n
}

define internal i64 @gown.bufio.Writer.Buffered(ptr %owner) {
  %field = getelementptr %bufio.writer, ptr %owner, i32 0, i32 2
  %n = load i64, ptr %field, align 8
  ret i64 %n
}

define internal i64 @gown.bufio.Writer.Available(ptr %owner) {
  %size = call i64 @gown.bufio.Writer.Size(ptr %owner)
  %n = call i64 @gown.bufio.Writer.Buffered(ptr %owner)
  %left = sub i64 %size, %n
  ret i64 %left
}

define internal void @bufio.remember(ptr %owner, i64 %used, %error %err) {
  %count = getelementptr %bufio.writer, ptr %owner, i32 0, i32 2
  %cause = getelementptr %bufio.writer, ptr %owner, i32 0, i32 3
  store i64 %used, ptr %count, align 8
  store %error %err, ptr %cause, align 8
  ret void
}

define internal %error @gown.bufio.Writer.Flush(ptr %owner) {
  %state = load %bufio.writer, ptr %owner, align 8
  %out = extractvalue %bufio.writer %state, 1
  %n = extractvalue %bufio.writer %state, 2
  %saved = extractvalue %bufio.writer %state, 3
  %result = call { i64, %error } @gown.bufio.flush(ptr %out, ptr %owner, i64 %n, %error %saved)
  %used = extractvalue { i64, %error } %result, 0
  %err = extractvalue { i64, %error } %result, 1
  call void @bufio.remember(ptr %owner, i64 %used, %error %err)
  ret %error %err
}

define internal { i64, %error } @bufio.data(ptr %owner, ptr %p, i64 %mode) {
  %state = load %bufio.writer, ptr %owner, align 8
  %out = extractvalue %bufio.writer %state, 1
  %n = extractvalue %bufio.writer %state, 2
  %saved = extractvalue %bufio.writer %state, 3
  %result = call { i64, i64, %error } @gown.bufio.writeData(ptr %out, ptr %owner, i64 %n, %error %saved, ptr %p, i64 %mode)
  %count = extractvalue { i64, i64, %error } %result, 0
  %used = extractvalue { i64, i64, %error } %result, 1
  %err = extractvalue { i64, i64, %error } %result, 2
  call void @bufio.remember(ptr %owner, i64 %used, %error %err)
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}

define internal { i64, %error } @bufio.code(ptr %owner, i64 %p, i64 %mode) {
  %state = load %bufio.writer, ptr %owner, align 8
  %out = extractvalue %bufio.writer %state, 1
  %n = extractvalue %bufio.writer %state, 2
  %saved = extractvalue %bufio.writer %state, 3
  %result = call { i64, i64, %error } @gown.bufio.writeCode(ptr %out, ptr %owner, i64 %n, %error %saved, i64 %p, i64 %mode)
  %count = extractvalue { i64, i64, %error } %result, 0
  %used = extractvalue { i64, i64, %error } %result, 1
  %err = extractvalue { i64, i64, %error } %result, 2
  call void @bufio.remember(ptr %owner, i64 %used, %error %err)
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}

define internal { i64, %error } @gown.bufio.Writer.Write(ptr %owner, ptr %p) {
  %r = call { i64, %error } @bufio.data(ptr %owner, ptr %p, i64 1)
  ret { i64, %error } %r
}

define internal { i64, %error } @gown.bufio.Writer.WriteString(ptr %owner, ptr %p) {
  %r = call { i64, %error } @bufio.data(ptr %owner, ptr %p, i64 0)
  ret { i64, %error } %r
}

define internal { i64, %error } @gown.bufio.Writer.WriteRune(ptr %owner, i64 %code) {
  %r = call { i64, %error } @bufio.code(ptr %owner, i64 %code, i64 0)
  ret { i64, %error } %r
}

define internal %error @gown.bufio.Writer.WriteByte(ptr %owner, i64 %byte) {
  %r = call { i64, %error } @bufio.code(ptr %owner, i64 %byte, i64 1)
  %err = extractvalue { i64, %error } %r, 1
  ret %error %err
}

define internal { i64, %error } @gown.bufio.Writer.ReadFrom(ptr %owner, ptr %src) {
  %state = load %bufio.writer, ptr %owner, align 8
  %out = extractvalue %bufio.writer %state, 1
  %n = extractvalue %bufio.writer %state, 2
  %saved = extractvalue %bufio.writer %state, 3
  %result = call { i64, i64, %error, %error } @gown.bufio.fillFrom(ptr %out, ptr %owner, i64 %n, %error %saved, ptr %src)
  %count = extractvalue { i64, i64, %error, %error } %result, 0
  %used = extractvalue { i64, i64, %error, %error } %result, 1
  %sticky = extractvalue { i64, i64, %error, %error } %result, 2
  %err = extractvalue { i64, i64, %error, %error } %result, 3
  call void @bufio.remember(ptr %owner, i64 %used, %error %sticky)
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}
