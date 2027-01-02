; Only the source is borrowed. The transform and selector buffers
; belong to the reader. The first Read validates the file header.
define internal %compressed.stream @gown.bzip2.NewReader(ptr %source) {
  %storage = call { %buf, %buf } @gown.bzip2.initReader()
  %table = extractvalue { %buf, %buf } %storage, 0
  %bufmem = extractvalue { %buf, %buf } %storage, 1
  %a = insertvalue %compressed.stream zeroinitializer, ptr %source, 0
  %b = insertvalue %compressed.stream %a, %buf %table, 1
  %c = insertvalue %compressed.stream %b, %buf %bufmem, 2
  ret %compressed.stream %c
}

define internal { i64, %error } @gown.bzip2.reader.Read(ptr %s, ptr %p) {
  %source = load ptr, ptr %s
  %table = getelementptr %compressed.stream, ptr %s, i32 0, i32 1
  %window = getelementptr %compressed.stream, ptr %s, i32 0, i32 2
  %status = getelementptr %compressed.stream, ptr %s, i32 0, i32 3
  %pending = getelementptr %compressed.stream, ptr %s, i32 0, i32 4
  %result = call { i64, %error } @gown.bzip2.read(ptr %source, ptr %table, ptr %window, ptr %status, ptr %pending, ptr %p)
  ret { i64, %error } %result
}
