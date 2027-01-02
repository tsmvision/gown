; Both handles own their counters, 512-byte block and persistent error.
; Their exclusive stream loans and method signatures are checked before IR.
define internal %compressed.stream @tar.stream(ptr %io) {
  %buffers = call { %buf, %buf } @gown.tar.initStream()
  %counters = extractvalue { %buf, %buf } %buffers, 0
  %block = extractvalue { %buf, %buf } %buffers, 1
  %a = insertvalue %compressed.stream zeroinitializer, ptr %io, 0
  %b = insertvalue %compressed.stream %a, %buf %counters, 1
  %stream = insertvalue %compressed.stream %b, %buf %block, 2
  ret %compressed.stream %stream
}

define internal %compressed.stream @gown.tar.NewWriter(ptr %dst) {
  %stream = call %compressed.stream @tar.stream(ptr %dst)
  ret %compressed.stream %stream
}

define internal %compressed.stream @gown.tar.NewReader(ptr %src) {
  %stream = call %compressed.stream @tar.stream(ptr %src)
  ret %compressed.stream %stream
}

define internal NEXT_RESULT @gown.tar.Reader.Next(ptr %s) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %block = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call NEXT_RESULT @gown.tar.next(ptr %io, ptr %state, ptr %block, ptr %status)
  ret NEXT_RESULT %result
}

define internal { i64, %error } @gown.tar.Reader.Read(ptr %s, ptr %p) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.tar.read(ptr %io, ptr %state, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.tar.Writer.WriteHeader(ptr %s, ptr %p) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %block = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.tar.writeHeader(ptr %io, ptr %state, ptr %block, ptr %status, ptr %p)
  ret %error %result
}

define internal { i64, %error } @gown.tar.Writer.Write(ptr %s, ptr %p) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.tar.write(ptr %io, ptr %state, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.tar.Writer.Flush(ptr %s) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %block = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.tar.flush(ptr %io, ptr %state, ptr %block, ptr %status)
  ret %error %result
}

define internal %error @gown.tar.Writer.Close(ptr %s) {
  %io = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %block = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.tar.closeWriter(ptr %io, ptr %state, ptr %block, ptr %status)
  ret %error %result
}
