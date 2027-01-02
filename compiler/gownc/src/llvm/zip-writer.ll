; This adapter holds a checked destination pointer alongside the Gown state.
; Entries borrow that slot exclusively and keep the result of their creation.
%zip.writer = type { ptr, WRITER_STATE, %error }
%zip.entry = type { ptr, %error }

define internal %zip.writer @gown.zip.NewWriter(ptr %dst) {
  %owned = call WRITER_STATE @gown.zip.initWriter()
  %a = insertvalue %zip.writer zeroinitializer, ptr %dst, 0
  %w = insertvalue %zip.writer %a, WRITER_STATE %owned, 1
  ret %zip.writer %w
}

define internal void @zip.release(%zip.writer %w) {
  %owned = extractvalue %zip.writer %w, 1
  call void @gown.zip.releaseWriter(WRITER_STATE %owned)
  ret void
}

define internal { %zip.entry, %error } @zip.entry.result(ptr %s, %error %err) {
  %a = insertvalue %zip.entry zeroinitializer, ptr %s, 0
  %entry = insertvalue %zip.entry %a, %error %err, 1
  %b = insertvalue { %zip.entry, %error } zeroinitializer, %zip.entry %entry, 0
  %result = insertvalue { %zip.entry, %error } %b, %error %err, 1
  ret { %zip.entry, %error } %result
}

define internal { %zip.entry, %error } @gown.zip.Writer.Create(ptr %s, ptr %name) {
  %dst = load ptr, ptr %s
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %err = call %error @gown.zip.create(ptr %dst, ptr %state, ptr %status, ptr %name)
  %result = call { %zip.entry, %error } @zip.entry.result(ptr %s, %error %err)
  ret { %zip.entry, %error } %result
}

define internal { %zip.entry, %error } @gown.zip.Writer.CreateHeader(ptr %s, FILE_HEADER %h) {
  %dst = load ptr, ptr %s
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %err = call %error @gown.zip.createHeader(ptr %dst, ptr %state, ptr %status, FILE_HEADER %h)
  %result = call { %zip.entry, %error } @zip.entry.result(ptr %s, %error %err)
  ret { %zip.entry, %error } %result
}

define internal { i64, %error } @gown.zip.entry.Write(ptr %handle, ptr %p) {
  %s = load ptr, ptr %handle
  %errorField = getelementptr %zip.entry, ptr %handle, i32 0, i32 1
  %initial = load %error, ptr %errorField
  %dst = load ptr, ptr %s
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %result = call { i64, %error } @gown.zip.writeMember(ptr %dst, ptr %state, ptr %status, %error %initial, ptr %p)
  ret { i64, %error } %result
}

define internal %error @gown.zip.Writer.SetComment(ptr %s, ptr %value) {
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %result = call %error @gown.zip.commentWriter(ptr %state, ptr %status, ptr %value)
  ret %error %result
}

define internal %error @gown.zip.Writer.SetOffset(ptr %s, i64 %offset) {
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %result = call %error @gown.zip.offsetWriter(ptr %state, ptr %status, i64 %offset)
  ret %error %result
}

define internal %error @gown.zip.Writer.Flush(ptr %s) {
  %dst = load ptr, ptr %s
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %result = call %error @gown.zip.flushWriter(ptr %dst, ptr %state, ptr %status)
  ret %error %result
}

define internal %error @gown.zip.Writer.Close(ptr %s) {
  %dst = load ptr, ptr %s
  %state = getelementptr %zip.writer, ptr %s, i32 0, i32 1
  %status = getelementptr %zip.writer, ptr %s, i32 0, i32 2
  %result = call %error @gown.zip.closeWriter(ptr %dst, ptr %state, ptr %status)
  ret %error %result
}
