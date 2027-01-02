; LZW handles retain one exclusive endpoint loan and own two buffers.
; All coding and error handling runs in the checked Gown package.
%lzw.stream = type { ptr, %buf, %buf, %error, %error }

define internal %lzw.stream @lzw.init(ptr %stream, i64 %order, i64 %width, i64 %writing) {
  %state = call { %buf, %buf, %error } @gown.lzw.initStream(i64 %order, i64 %width, i64 %writing)
  %dict = extractvalue { %buf, %buf, %error } %state, 0
  %bytes = extractvalue { %buf, %buf, %error } %state, 1
  %status = extractvalue { %buf, %buf, %error } %state, 2
  %a = insertvalue %lzw.stream zeroinitializer, ptr %stream, 0
  %b = insertvalue %lzw.stream %a, %buf %dict, 1
  %c = insertvalue %lzw.stream %b, %buf %bytes, 2
  %d = insertvalue %lzw.stream %c, %error %status, 3
  ret %lzw.stream %d
}

define internal %lzw.stream @gown.lzw.NewWriter(ptr %target, i64 %order, i64 %width) {
  %result = call %lzw.stream @lzw.init(ptr %target, i64 %order, i64 %width, i64 1)
  ret %lzw.stream %result
}

define internal %lzw.stream @gown.lzw.NewReader(ptr %source, i64 %order, i64 %width) {
  %result = call %lzw.stream @lzw.init(ptr %source, i64 %order, i64 %width, i64 0)
  ret %lzw.stream %result
}

define internal { i64, %error } @gown.lzw.Writer.Write(ptr %s, ptr %p) {
  %target = load ptr, ptr %s
  %dict = getelementptr %lzw.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %lzw.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %lzw.stream, ptr %s, i32 0, i32 3
  %result = call { i64, %error } @gown.lzw.write(ptr %target, ptr %dict, ptr %buf, ptr %status, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.lzw.Writer.Close(ptr %s) {
  %target = load ptr, ptr %s
  %dict = getelementptr %lzw.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %lzw.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %lzw.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.lzw.finish(ptr %target, ptr %dict, ptr %buf, ptr %status)
  ret %error %result
}

define internal { i64, %error } @gown.lzw.Reader.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %dict = getelementptr %lzw.stream, ptr %s, i32 0, i32 1
  %buf = getelementptr %lzw.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %lzw.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %lzw.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.lzw.read(ptr %source, ptr %dict, ptr %buf, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.lzw.Reader.Close(ptr %s) {
  %status = getelementptr %lzw.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.lzw.stop(ptr %status)
  ret %error %result
}
