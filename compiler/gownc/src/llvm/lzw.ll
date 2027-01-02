; LZW handles retain one exclusive endpoint loan and own two buffers.
; All coding and error handling runs in the checked Gown package.

define internal %compressed.stream @lzw.init(ptr %stream, i64 %order, i64 %width, i64 %writing) {
  %state = call { %buf, %buf, %error } @gown.lzw.initStream(i64 %order, i64 %width, i64 %writing)
  %dict = extractvalue { %buf, %buf, %error } %state, 0
  %bytes = extractvalue { %buf, %buf, %error } %state, 1
  %status = extractvalue { %buf, %buf, %error } %state, 2
  %a = insertvalue %compressed.stream zeroinitializer, ptr %stream, 0
  %b = insertvalue %compressed.stream %a, %buf %dict, 1
  %c = insertvalue %compressed.stream %b, %buf %bytes, 2
  %d = insertvalue %compressed.stream %c, %error %status, 3
  ret %compressed.stream %d
}

define internal %compressed.stream @gown.lzw.NewWriter(ptr %target, i64 %order, i64 %width) {
  %result = call %compressed.stream @lzw.init(ptr %target, i64 %order, i64 %width, i64 1)
  ret %compressed.stream %result
}

define internal %compressed.stream @gown.lzw.NewReader(ptr %source, i64 %order, i64 %width) {
  %result = call %compressed.stream @lzw.init(ptr %source, i64 %order, i64 %width, i64 0)
  ret %compressed.stream %result
}

define internal { i64, %error } @gown.lzw.Writer.Write(ptr %s, ptr %p) {
  %target = load ptr, ptr %s
  %dict = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.lzw.write(ptr %target, ptr %dict, ptr %buf, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.lzw.Writer.Close(ptr %s) {
  %target = load ptr, ptr %s
  %dict = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.lzw.finish(ptr %target, ptr %dict, ptr %buf, ptr %status)
  ret %error %result
}

define internal { i64, %error } @gown.lzw.Reader.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %dict = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %compressed.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.lzw.read(ptr %source, ptr %dict, ptr %buf, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.lzw.Reader.Close(ptr %s) {
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.lzw.stop(ptr %status)
  ret %error %result
}
