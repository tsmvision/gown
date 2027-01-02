; CSV shares bufio.Writer's owned storage and borrowed destination. Only
; the delimiter and line-ending policy are visible to the Gown caller.
%csv.writer = type { %bufio.writer, i64, i64 }

define internal %csv.writer @gown.csv.NewWriter(ptr %target) {
  %buf = call %bufio.writer @gown.bufio.NewWriter(ptr %target)
  %init = insertvalue %csv.writer zeroinitializer, %bufio.writer %buf, 0
  %writer = insertvalue %csv.writer %init, i64 44, 1
  ret %csv.writer %writer
}

define internal %error @gown.csv.Writer.Write(ptr %owner, ptr %record) {
  %commaPtr = getelementptr %csv.writer, ptr %owner, i32 0, i32 1
  %linePtr = getelementptr %csv.writer, ptr %owner, i32 0, i32 2
  %comma = load i64, ptr %commaPtr, align 8
  %crlf = load i64, ptr %linePtr, align 8
  %err = call %error @gown.csv.writeRecord(ptr %owner, ptr %record, i64 %comma, i64 %crlf)
  ret %error %err
}

define internal void @gown.csv.Writer.Flush(ptr %owner) {
  %err = call %error @gown.bufio.Writer.Flush(ptr %owner)
  ret void
}

define internal %error @gown.csv.Writer.Error(ptr %owner) {
  %slot = getelementptr %bufio.writer, ptr %owner, i32 0, i32 3
  %err = load %error, ptr %slot, align 8
  ret %error %err
}
