define internal { %compressed.stream, %error } @gown.zlib.NewReaderDict(ptr %source, ptr %dict) {
  %init = call { %buf, %buf, %error } @gown.zlib.initReader(ptr %source, ptr %dict)
  %result = call { %compressed.stream, %error } @compressed.wrap(ptr %source, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewReader(ptr %source) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %result = call { %compressed.stream, %error } @gown.zlib.NewReaderDict(ptr %source, ptr %empty)
  ret { %compressed.stream, %error } %result
}

define internal %error @gown.zlib.reader.Close(ptr %s) {
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.flate.closeReader(ptr %status)
  ret %error %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewWriterLevelDict(ptr %sink, i64 %level, ptr %dict) {
  %init = call { %buf, %buf, %error } @gown.zlib.initWriter(i64 %level, ptr %dict, i64 1)
  %result = call { %compressed.stream, %error } @compressed.wrap(ptr %sink, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal { %compressed.stream, %error } @gown.zlib.NewWriterLevel(ptr %sink, i64 %level) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %init = call { %buf, %buf, %error } @gown.zlib.initWriter(i64 %level, ptr %empty, i64 0)
  %result = call { %compressed.stream, %error } @compressed.wrap(ptr %sink, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}
