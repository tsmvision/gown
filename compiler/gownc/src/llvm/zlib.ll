; Zlib owns the same workspace as raw DEFLATE. Only the input or output
; loan survives construction. The reader validates the header eagerly.
define internal { %compressed.stream, %error } @zlib.stream(ptr %endpoint, { %buf, %buf, %error } %init) {
  %state = extractvalue { %buf, %buf, %error } %init, 0
  %data = extractvalue { %buf, %buf, %error } %init, 1
  %status = extractvalue { %buf, %buf, %error } %init, 2
  %a = insertvalue %compressed.stream zeroinitializer, ptr %endpoint, 0
  %b = insertvalue %compressed.stream %a, %buf %state, 1
  %c = insertvalue %compressed.stream %b, %buf %data, 2
  %writer = insertvalue %compressed.stream %c, %error %status, 3
  %pair = insertvalue { %compressed.stream, %error } zeroinitializer, %compressed.stream %writer, 0
  %result = insertvalue { %compressed.stream, %error } %pair, %error %status, 1
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewReaderDict(ptr %source, ptr %dict) {
  %init = call { %buf, %buf, %error } @gown.zlib.initReader(ptr %source, ptr %dict)
  %result = call { %compressed.stream, %error } @zlib.stream(ptr %source, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewReader(ptr %source) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %result = call { %compressed.stream, %error } @gown.zlib.NewReaderDict(ptr %source, ptr %empty)
  ret { %compressed.stream, %error } %result
}

define internal { i64, %error } @gown.zlib.reader.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %window = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %compressed.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.zlib.read(ptr %source, ptr %table, ptr %window, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.zlib.reader.Close(ptr %s) {
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.flate.closeReader(ptr %status)
  ret %error %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewWriterLevelDict(ptr %sink, i64 %level, ptr %dict) {
  %init = call { %buf, %buf, %error } @gown.zlib.initWriter(i64 %level, ptr %dict, i64 1)
  %result = call { %compressed.stream, %error } @zlib.stream(ptr %sink, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewWriterLevel(ptr %sink, i64 %level) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %init = call { %buf, %buf, %error } @gown.zlib.initWriter(i64 %level, ptr %empty, i64 0)
  %result = call { %compressed.stream, %error } @zlib.stream(ptr %sink, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal %compressed.stream @gown.zlib.NewWriter(ptr %sink) {
  %pair = call { %compressed.stream, %error } @gown.zlib.NewWriterLevel(ptr %sink, i64 -1)
  %writer = extractvalue { %compressed.stream, %error } %pair, 0
  ret %compressed.stream %writer
}

define internal { i64, %error } @gown.zlib.Writer.Write(ptr %s, ptr %p) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.zlib.write(ptr %sink, ptr %state, ptr %data, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @zlib.finish(ptr %s, i64 %last) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.zlib.finish(ptr %sink, ptr %state, ptr %data, ptr %status, i64 %last)
  ret %error %result
}

define internal %error @gown.zlib.Writer.Flush(ptr %s) {
  %result = call %error @zlib.finish(ptr %s, i64 0)
  ret %error %result
}

define internal %error @gown.zlib.Writer.Close(ptr %s) {
  %result = call %error @zlib.finish(ptr %s, i64 1)
  ret %error %result
}
