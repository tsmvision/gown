; Shared zlib and gzip I/O. Framing and checksums stay in checked Gown.
define internal { i64, %error } @gown.READER.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %window = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %compressed.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.PKG.read(ptr %source, ptr %table, ptr %window, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}

define internal %compressed.stream @gown.PKG.NewWriter(ptr %sink) {
  %pair = call { %compressed.stream, %error } @gown.PKG.NewWriterLevel(ptr %sink, i64 -1)
  %writer = extractvalue { %compressed.stream, %error } %pair, 0
  ret %compressed.stream %writer
}

define internal { i64, %error } @gown.PKG.Writer.Write(ptr %s, ptr %p) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.PKG.write(ptr %sink, ptr %state, ptr %data, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @PKG.finish(ptr %s, i64 %last) {
  %sink = load ptr, ptr %s
  %state = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %data = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.PKG.finish(ptr %sink, ptr %state, ptr %data, ptr %status, i64 %last)
  ret %error %result
}

define internal %error @gown.PKG.Writer.Flush(ptr %s) {
  %result = call %error @PKG.finish(ptr %s, i64 0)
  ret %error %result
}

define internal %error @gown.PKG.Writer.Close(ptr %s) {
  %result = call %error @PKG.finish(ptr %s, i64 1)
  ret %error %result
}
