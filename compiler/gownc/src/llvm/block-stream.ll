; A nonmoving adapter owns both staging areas. The borrowed endpoint,
; unread input count, staged output interval, two errors, closed or padded flag and alphabet
; survive across calls. The temporary views never own their data.
%CODEC.stream = type { ptr, [1024 x i8], [1024 x i8], i64, i64, i64, %error, %error, i64, i64 }

define internal %CODEC.stream @gown.CODEC.NewEncoder(ALPHABET_PARAMptr %writer) {
  %base = insertvalue %CODEC.stream zeroinitializer, ptr %writer, 0
  %s = insertvalue %CODEC.stream %base, i64 INITIAL_ALPHABET, 9
  ret %CODEC.stream %s
}

define internal %CODEC.stream @gown.CODEC.NewDecoder(ALPHABET_PARAMptr %reader) {
  %base = insertvalue %CODEC.stream zeroinitializer, ptr %reader, 0
  %s = insertvalue %CODEC.stream %base, i64 INITIAL_ALPHABET, 9
  ret %CODEC.stream %s
}

define internal void @CODEC.views(ptr %s, ptr %src, ptr %dst) {
  %a = getelementptr %CODEC.stream, ptr %s, i32 0, i32 1
  %b = getelementptr %CODEC.stream, ptr %s, i32 0, i32 2
  %input = insertvalue %buf { ptr null, i64 1024, i64 1024 }, ptr %a, 0
  %output = insertvalue %buf { ptr null, i64 1024, i64 1024 }, ptr %b, 0
  store %buf %input, ptr %src, align 8
  store %buf %output, ptr %dst, align 8
  ret void
}

define internal { i64, %error } @gown.CODEC.encoder.Write(ptr %s, ptr %data) {
entry:
  %status = getelementptr %CODEC.stream, ptr %s, i32 0, i32 6
  %previous = load %error, ptr %status, align 8
  %cause = extractvalue %error %previous, 0
  %failed = icmp ne ptr %cause, null
  br i1 %failed, label %stop, label %encode
stop:
  %old = insertvalue { i64, %error } zeroinitializer, %error %previous, 1
  ret { i64, %error } %old
encode:
  %selection = getelementptr %CODEC.stream, ptr %s, i32 0, i32 9
  %variant = load i64, ptr %selection, align 8
  %pending = alloca %buf, align 8
  %out = alloca %buf, align 8
  call void @CODEC.views(ptr %s, ptr %pending, ptr %out)
  %writer = load ptr, ptr %s, align 8
  %used = getelementptr %CODEC.stream, ptr %s, i32 0, i32 3
  %flag = getelementptr %CODEC.stream, ptr %s, i32 0, i32 8
  %closed = load i64, ptr %flag, align 8
  %result = call { i64, %error } @gown.CODEC.streamWrite(ALPHABET_PARAMptr %writer, ptr %pending, ptr %out, ptr %used, i64 %closed, ptr %data)
  %problem = extractvalue { i64, %error } %result, 1
  store %error %problem, ptr %status, align 8
  ret { i64, %error } %result
}

define internal %error @gown.CODEC.encoder.Close(ptr %s) {
entry:
  %status = getelementptr %CODEC.stream, ptr %s, i32 0, i32 6
  %previous = load %error, ptr %status, align 8
  %cause = extractvalue %error %previous, 0
  %failed = icmp ne ptr %cause, null
  %flag = getelementptr %CODEC.stream, ptr %s, i32 0, i32 8
  %closed = load i64, ptr %flag, align 8
  %done = icmp ne i64 %closed, 0
  %stop = or i1 %done, %failed
  br i1 %stop, label %end, label %flush
end:
  ret %error %previous
flush:
  store i64 1, ptr %flag, align 8
  %selection = getelementptr %CODEC.stream, ptr %s, i32 0, i32 9
  %variant = load i64, ptr %selection, align 8
  %pending = alloca %buf, align 8
  %out = alloca %buf, align 8
  call void @CODEC.views(ptr %s, ptr %pending, ptr %out)
  %writer = load ptr, ptr %s, align 8
  %used = getelementptr %CODEC.stream, ptr %s, i32 0, i32 3
  %result = call %error @gown.CODEC.streamClose(ALPHABET_PARAMptr %writer, ptr %pending, ptr %out, ptr %used)
  store %error %result, ptr %status, align 8
  ret %error %result
}

define internal { i64, %error } @gown.CODEC.decoder.Read(ptr %s, ptr %dst) {
entry:
  %length = getelementptr %buf, ptr %dst, i32 0, i32 1
  %size = load i64, ptr %length, align 8
  %empty = icmp eq i64 %size, 0
  br i1 %empty, label %noop, label %check
noop:
  ret { i64, %error } zeroinitializer
check:
  %status = getelementptr %CODEC.stream, ptr %s, i32 0, i32 6
  %previous = load %error, ptr %status, align 8
  %cause = extractvalue %error %previous, 0
  %failed = icmp ne ptr %cause, null
  br i1 %failed, label %stop, label %decode
stop:
  %old = insertvalue { i64, %error } zeroinitializer, %error %previous, 1
  ret { i64, %error } %old
decode:
  %selection = getelementptr %CODEC.stream, ptr %s, i32 0, i32 9
  %variant = load i64, ptr %selection, align 8
  %ended = getelementptr %CODEC.stream, ptr %s, i32 0, i32 8
  %input = alloca %buf, align 8
  %out = alloca %buf, align 8
  call void @CODEC.views(ptr %s, ptr %input, ptr %out)
  %reader = load ptr, ptr %s, align 8
  %used = getelementptr %CODEC.stream, ptr %s, i32 0, i32 3
  %start = getelementptr %CODEC.stream, ptr %s, i32 0, i32 4
  %end = getelementptr %CODEC.stream, ptr %s, i32 0, i32 5
  %pending = getelementptr %CODEC.stream, ptr %s, i32 0, i32 7
  %saved = load %error, ptr %pending, align 8
  %result = call { i64, %error, %error } @gown.CODEC.streamRead(ALPHABET_PARAMREAD_STATEptr %reader, ptr %input, ptr %out, ptr %used, ptr %start, ptr %end, %error %saved, ptr %dst)
  %count = extractvalue { i64, %error, %error } %result, 0
  %problem = extractvalue { i64, %error, %error } %result, 1
  %next = extractvalue { i64, %error, %error } %result, 2
  store %error %problem, ptr %status, align 8
  store %error %next, ptr %pending, align 8
  %a = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %b = insertvalue { i64, %error } %a, %error %problem, 1
  ret { i64, %error } %b
}
