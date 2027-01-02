define internal { %compressed.stream, %error } @gown.gzip.NewReader(ptr %source) {
  %init = call { %buf, %buf, %error } @gown.gzip.initReader(ptr %source)
  %result = call { %compressed.stream, %error } @compressed.wrap(ptr %source, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}

define internal %error @gown.gzip.Reader.Close(ptr %s) {
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.gzip.closeReader(ptr %table, ptr %status)
  ret %error %result
}

define internal void @gown.gzip.Reader.Multistream(ptr %s, i64 %enabled) {
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  call void @gown.gzip.multistream(ptr %table, i64 %enabled)
  ret void
}

define internal { %compressed.stream, %error } @gown.gzip.NewWriterLevel(ptr %sink, i64 %level) {
  %init = call { %buf, %buf, %error } @gown.gzip.initWriter(i64 %level)
  %result = call { %compressed.stream, %error } @compressed.wrap(ptr %sink, { %buf, %buf, %error } %init)
  ret { %compressed.stream, %error } %result
}
