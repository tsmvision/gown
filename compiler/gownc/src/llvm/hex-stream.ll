; The borrowed interface stays in its declaring scope. Scratch bytes are
; part of the adapter and are exposed only through a temporary descriptor.
%codec.stream = type { ptr, [1024 x i8], i64, i64, %error }

define internal %codec.stream @gown.hex.NewEncoder(ptr %writer) {
  %s = insertvalue %codec.stream zeroinitializer, ptr %writer, 0
  ret %codec.stream %s
}

define internal %codec.stream @gown.hex.NewDecoder(ptr %reader) {
  %s = insertvalue %codec.stream zeroinitializer, ptr %reader, 0
  ret %codec.stream %s
}

define internal void @codec.scratch(ptr %s, ptr %view) {
  %storage = getelementptr %codec.stream, ptr %s, i32 0, i32 1
  %bufval = insertvalue %buf { ptr null, i64 1024, i64 1024 }, ptr %storage, 0
  store %buf %bufval, ptr %view, align 8
  ret void
}

define internal { i64, %error } @gown.hex.encoder.Write(ptr %s, ptr %data) {
  %scratch = alloca %buf, align 8
  call void @codec.scratch(ptr %s, ptr %scratch)
  %out = load ptr, ptr %s, align 8
  %status = getelementptr %codec.stream, ptr %s, i32 0, i32 4
  %old = load %error, ptr %status, align 8
  %result = call { i64, %error } @gown.hex.streamWrite(ptr %out, ptr %scratch, %error %old, ptr %data)
  %errorval = extractvalue { i64, %error } %result, 1
  store %error %errorval, ptr %status, align 8
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.hex.decoder.Read(ptr %s, ptr %data) {
  %scratch = alloca %buf, align 8
  call void @codec.scratch(ptr %s, ptr %scratch)
  %in = load ptr, ptr %s, align 8
  %start = getelementptr %codec.stream, ptr %s, i32 0, i32 2
  %end = getelementptr %codec.stream, ptr %s, i32 0, i32 3
  %status = getelementptr %codec.stream, ptr %s, i32 0, i32 4
  %old = load %error, ptr %status, align 8
  %result = call { i64, %error } @gown.hex.streamRead(ptr %in, ptr %scratch, ptr %start, ptr %end, %error %old, ptr %data)
  %saved = extractvalue { i64, %error } %result, 1
  store %error %saved, ptr %status, align 8
  %a = load i64, ptr %start, align 8
  %b = load i64, ptr %end, align 8
  %left = sub i64 %b, %a
  %wait = icmp uge i64 %left, 2
  %buffered = insertvalue { i64, %error } %result, %error zeroinitializer, 1
  %visible = select i1 %wait, { i64, %error } %buffered, { i64, %error } %result
  ret { i64, %error } %visible
}
