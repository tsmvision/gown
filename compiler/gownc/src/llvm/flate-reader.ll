; The caller's dictionary is copied once. Only the source loan and the
; owned history and decoding tables survive the constructor.
define internal %compressed.stream @gown.flate.NewReaderDict(ptr %source, ptr %dict) {
  %state = call { %buf, %buf } @gown.flate.initReader(ptr %dict)
  %table = extractvalue { %buf, %buf } %state, 0
  %window = extractvalue { %buf, %buf } %state, 1
  %a = insertvalue %compressed.stream zeroinitializer, ptr %source, 0
  %b = insertvalue %compressed.stream %a, %buf %table, 1
  %c = insertvalue %compressed.stream %b, %buf %window, 2
  ret %compressed.stream %c
}

define internal %compressed.stream @gown.flate.NewReader(ptr %source) {
  %empty = alloca %buf
  store %buf zeroinitializer, ptr %empty
  %result = call %compressed.stream @gown.flate.NewReaderDict(ptr %source, ptr %empty)
  ret %compressed.stream %result
}

define internal { i64, %error } @gown.flate.decompressor.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %window = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %compressed.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.flate.read(ptr %source, ptr %table, ptr %window, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.flate.decompressor.Close(ptr %s) {
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.flate.closeReader(ptr %status)
  ret %error %result
}
