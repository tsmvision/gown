; Print the same owned message as InvalidByteError.Error and release it.
@.hex.format = private constant [8 x i8] c"%s%.*s\0A\00"

define internal void @hex.print(ptr %context, i64 %value) {
entry:
  %s = call %buf @gown.hex.InvalidByteError.Error(i64 %value)
  %text = extractvalue %buf %s, 0
  %length = extractvalue %buf %s, 1
  %width = trunc i64 %length to i32
  call i32 (ptr, ...) @printf(ptr @.hex.format, ptr %context, i32 %width, ptr %text)
  call void @buf.drop(%buf %s)
  ret void
}
