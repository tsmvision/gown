; The returned writer owns its workspace and retains the output loan.
; The shared dictionary is copied by initWriter and never retained.
define internal { %compressed.stream, %error } @gown.flate.NewWriterDict(ptr %sink, i64 %level, ptr %dict) {
  %init = call { %buf, %buf, %error } @gown.flate.initWriter(i64 %level, ptr %dict)
  %state = extractvalue { %buf, %buf, %error } %init, 0
  %data = extractvalue { %buf, %buf, %error } %init, 1
  %status = extractvalue { %buf, %buf, %error } %init, 2
  %a = insertvalue %compressed.stream zeroinitializer, ptr %sink, 0
  %b = insertvalue %compressed.stream %a, %buf %state, 1
  %c = insertvalue %compressed.stream %b, %buf %data, 2
  %writer = insertvalue %compressed.stream %c, %error %status, 3
  %pair = insertvalue { %compressed.stream, %error } zeroinitializer, %compressed.stream %writer, 0
  %result = insertvalue { %compressed.stream, %error } %pair, %error %status, 1
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.flate.NewWriter(ptr %sink, i64 %level) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %result = call { %compressed.stream, %error } @gown.flate.NewWriterDict(ptr %sink, i64 %level, ptr %empty)
  ret { %compressed.stream, %error } %result
}

define internal { i64, %error } @gown.flate.Writer.Write(ptr %s, ptr %p) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.flate.write(ptr %sink, ptr %state, ptr %data, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @flate.finish(ptr %s, i64 %last) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.flate.finish(ptr %sink, ptr %state, ptr %data, ptr %status, i64 %last)
  ret %error %result
}

define internal %error @gown.flate.Writer.Flush(ptr %s) {
  %result = call %error @flate.finish(ptr %s, i64 0)
  ret %error %result
}

define internal %error @gown.flate.Writer.Close(ptr %s) {
  %result = call %error @flate.finish(ptr %s, i64 1)
  ret %error %result
}
