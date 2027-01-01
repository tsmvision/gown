; One owned window, the exclusive reader, start, end, last byte,
; last rune width, pending input error and availability of a WriteTo slot.
%bufio.reader = type { %buf, ptr, i64, i64, i64, i64, %error, i64 }

define internal %bufio.reader @gown.bufio.NewReaderSize(ptr %src, i64 %requested) {
  %small = icmp slt i64 %requested, 16
  %size = select i1 %small, i64 16, i64 %requested
  %data = call %buf @buf.make(i64 %size, i64 %size, i64 1)
  %a = insertvalue %bufio.reader zeroinitializer, %buf %data, 0
  %b = insertvalue %bufio.reader %a, ptr %src, 1
  %c = insertvalue %bufio.reader %b, i64 -1, 4
  %d = insertvalue %bufio.reader %c, i64 -1, 5
  ret %bufio.reader %d
}

define internal %bufio.reader @gown.bufio.NewReader(ptr %src) {
  %r = call %bufio.reader @gown.bufio.NewReaderSize(ptr %src, i64 4096)
  ret %bufio.reader %r
}

define internal %bufio.reader @gown.internal.bufferDirectSize(ptr %src, i64 %size) {
  %r = call %bufio.reader @gown.bufio.NewReaderSize(ptr %src, i64 %size)
  %direct = insertvalue %bufio.reader %r, i64 1, 7
  ret %bufio.reader %direct
}

define internal %bufio.reader @gown.internal.bufferDirect(ptr %src) {
  %r = call %bufio.reader @gown.internal.bufferDirectSize(ptr %src, i64 4096)
  ret %bufio.reader %r
}

define internal i64 @gown.bufio.Reader.Size(ptr %owner) {
  %data = load %buf, ptr %owner, align 8
  %n = extractvalue %buf %data, 1
  ret i64 %n
}

define internal i64 @gown.bufio.Reader.Buffered(ptr %owner) {
  %state = load %bufio.reader, ptr %owner, align 8
  %start = extractvalue %bufio.reader %state, 2
  %end = extractvalue %bufio.reader %state, 3
  %n = sub i64 %end, %start
  ret i64 %n
}

define internal { i64, %error } @gown.bufio.Reader.Read(ptr %owner, ptr %arg) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, %error, %error } @gown.bufio.readBlock(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, ptr %arg)
  %count = extractvalue { i64, %error, %error } %result, 0
  %err = extractvalue { i64, %error, %error } %result, 1
  %next = extractvalue { i64, %error, %error } %result, 2
  store %error %next, ptr %pending, align 8
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}

define internal { i64, %error } @gown.bufio.Reader.Discard(ptr %owner, i64 %arg) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, %error, %error } @gown.bufio.discardInput(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %arg)
  %count = extractvalue { i64, %error, %error } %result, 0
  %err = extractvalue { i64, %error, %error } %result, 1
  %next = extractvalue { i64, %error, %error } %result, 2
  store %error %next, ptr %pending, align 8
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}

define internal { i64, i64, %error } @bufio.take(ptr %owner, i64 %raw) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, i64, %error, %error } @gown.bufio.readCode(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %raw)
  %value = extractvalue { i64, i64, %error, %error } %result, 0
  %size = extractvalue { i64, i64, %error, %error } %result, 1
  %err = extractvalue { i64, i64, %error, %error } %result, 2
  %next = extractvalue { i64, i64, %error, %error } %result, 3
  store %error %next, ptr %pending, align 8
  %a = insertvalue { i64, i64, %error } zeroinitializer, i64 %value, 0
  %b = insertvalue { i64, i64, %error } %a, i64 %size, 1
  %c = insertvalue { i64, i64, %error } %b, %error %err, 2
  ret { i64, i64, %error } %c
}

define internal { i64, i64, %error } @gown.bufio.Reader.ReadRune(ptr %owner) {
  %r = call { i64, i64, %error } @bufio.take(ptr %owner, i64 0)
  ret { i64, i64, %error } %r
}

define internal { i64, %error } @gown.bufio.Reader.ReadByte(ptr %owner) {
  %r = call { i64, i64, %error } @bufio.take(ptr %owner, i64 1)
  %value = extractvalue { i64, i64, %error } %r, 0
  %err = extractvalue { i64, i64, %error } %r, 2
  %a = insertvalue { i64, %error } zeroinitializer, i64 %value, 0
  %b = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %b
}

define internal %error @gown.bufio.Reader.UnreadByte(ptr %owner) {
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %err = call %error @gown.bufio.unread(ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, i64 1)
  ret %error %err
}

define internal %error @gown.bufio.Reader.UnreadRune(ptr %owner) {
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %err = call %error @gown.bufio.unread(ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, i64 0)
  ret %error %err
}

define internal { %buf, %error } @gown.bufio.Reader.Peek(ptr %owner, i64 %count) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, i64, %error, %error } @gown.bufio.peekInput(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %count)
  %lo = extractvalue { i64, i64, %error, %error } %result, 0
  %size = extractvalue { i64, i64, %error, %error } %result, 1
  %err = extractvalue { i64, i64, %error, %error } %result, 2
  %next = extractvalue { i64, i64, %error, %error } %result, 3
  store %error %next, ptr %pending, align 8
  %hi = add i64 %lo, %size
  %view = call %buf @buf.slice(ptr %owner, i64 %lo, i64 %hi, i64 1)
  %a = insertvalue { %buf, %error } zeroinitializer, %buf %view, 0
  %pair = insertvalue { %buf, %error } %a, %error %err, 1
  ret { %buf, %error } %pair
}

define internal { %buf, %error } @gown.bufio.Reader.ReadSlice(ptr %owner, i64 %delimiter) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, i64, %error, %error } @gown.bufio.readSegment(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %delimiter)
  %lo = extractvalue { i64, i64, %error, %error } %result, 0
  %size = extractvalue { i64, i64, %error, %error } %result, 1
  %err = extractvalue { i64, i64, %error, %error } %result, 2
  %next = extractvalue { i64, i64, %error, %error } %result, 3
  store %error %next, ptr %pending, align 8
  %hi = add i64 %lo, %size
  %view = call %buf @buf.slice(ptr %owner, i64 %lo, i64 %hi, i64 1)
  %a = insertvalue { %buf, %error } zeroinitializer, %buf %view, 0
  %pair = insertvalue { %buf, %error } %a, %error %err, 1
  ret { %buf, %error } %pair
}

define internal { %buf, i64, %error } @gown.bufio.Reader.ReadLine(ptr %owner) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, i64, i64, %error, %error } @gown.bufio.readLine(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved)
  %lo = extractvalue { i64, i64, i64, %error, %error } %result, 0
  %size = extractvalue { i64, i64, i64, %error, %error } %result, 1
  %err = extractvalue { i64, i64, i64, %error, %error } %result, 3
  %next = extractvalue { i64, i64, i64, %error, %error } %result, 4
  store %error %next, ptr %pending, align 8
  %hi = add i64 %lo, %size
  %view = call %buf @buf.slice(ptr %owner, i64 %lo, i64 %hi, i64 1)
  %a = insertvalue { %buf, i64, %error } zeroinitializer, %buf %view, 0
  %prefix = extractvalue { i64, i64, i64, %error, %error } %result, 2
  %b = insertvalue { %buf, i64, %error } %a, i64 %prefix, 1
  %pair = insertvalue { %buf, i64, %error } %b, %error %err, 2
  ret { %buf, i64, %error } %pair
}

define internal { %buf, %error } @gown.bufio.Reader.ReadBytes(ptr %owner, i64 %delimiter) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { %buf, %error, %error } @gown.bufio.collectFragments(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %delimiter)
  %data = extractvalue { %buf, %error, %error } %result, 0
  %err = extractvalue { %buf, %error, %error } %result, 1
  %next = extractvalue { %buf, %error, %error } %result, 2
  store %error %next, ptr %pending, align 8
  %a = insertvalue { %buf, %error } zeroinitializer, %buf %data, 0
  %pair = insertvalue { %buf, %error } %a, %error %err, 1
  ret { %buf, %error } %pair
}

define internal { %buf, %error } @gown.bufio.Reader.ReadString(ptr %owner, i64 %delimiter) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %result = call { %buf, %error, %error } @gown.bufio.collectText(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, i64 %delimiter)
  %data = extractvalue { %buf, %error, %error } %result, 0
  %err = extractvalue { %buf, %error, %error } %result, 1
  %next = extractvalue { %buf, %error, %error } %result, 2
  store %error %next, ptr %pending, align 8
  %a = insertvalue { %buf, %error } zeroinitializer, %buf %data, 0
  %pair = insertvalue { %buf, %error } %a, %error %err, 1
  ret { %buf, %error } %pair
}

define internal { i64, %error } @gown.bufio.Reader.WriteTo(ptr %owner, ptr %dst) {
  %state = load %bufio.reader, ptr %owner, align 8
  %src = extractvalue %bufio.reader %state, 1
  %start = getelementptr %bufio.reader, ptr %owner, i32 0, i32 2
  %end = getelementptr %bufio.reader, ptr %owner, i32 0, i32 3
  %last = getelementptr %bufio.reader, ptr %owner, i32 0, i32 4
  %width = getelementptr %bufio.reader, ptr %owner, i32 0, i32 5
  %pending = getelementptr %bufio.reader, ptr %owner, i32 0, i32 6
  %saved = load %error, ptr %pending, align 8
  %direct = extractvalue %bufio.reader %state, 7
  %result = call { i64, %error, %error, i64 } @gown.bufio.drainInput(ptr %src, ptr %owner, ptr %start, ptr %end, ptr %last, ptr %width, %error %saved, ptr %dst, i64 %direct)
  %n = extractvalue { i64, %error, %error, i64 } %result, 0
  %err = extractvalue { i64, %error, %error, i64 } %result, 1
  %next = extractvalue { i64, %error, %error, i64 } %result, 2
  %forward = extractvalue { i64, %error, %error, i64 } %result, 3
  store %error %next, ptr %pending, align 8
  %ready = icmp ne i64 %forward, 0
  br i1 %ready, label %delegate, label %done
delegate:
  ; Only an io.readerWriterTo projection has a method after Read.
  %object = load ptr, ptr %src, align 8
  %slot = getelementptr ptr, ptr %src, i64 2
  %write = load ptr, ptr %slot, align 8
  %tail = call { i64, %error } %write(ptr %object, ptr %dst)
  %count = extractvalue { i64, %error } %tail, 0
  %status = extractvalue { i64, %error } %tail, 1
  %total = call { i64, %error } @gown.bufio.addTransfer(i64 %n, i64 %count, %error %status)
  ret { i64, %error } %total
done:
  %a = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  %pair = insertvalue { i64, %error } %a, %error %err, 1
  ret { i64, %error } %pair
}

define internal { i64, %error } @gown.internal.bufferCopy(ptr %dst, ptr %src) {
  %pair = call { i64, %error } @gown.bufio.Reader.WriteTo(ptr %src, ptr %dst)
  ret { i64, %error } %pair
}
