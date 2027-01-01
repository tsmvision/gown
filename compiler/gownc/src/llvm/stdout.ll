; The checked renderer only emits NUL-free UTF-8. The fixed format keeps
; percent signs in user data literal. Precision bounds access to the slice.
@.fmt.text = private constant [5 x i8] c"%.*s\00"

define internal i64 @gown.internal.writeStdout(ptr %src) {
  %bytes = load %buf, ptr %src, align 8
  %len = extractvalue %buf %bytes, 1
  %large = icmp ugt i64 %len, 2147483647
  br i1 %large, label %fail, label %write
write:
  %size = trunc i64 %len to i32
  %p = extractvalue %buf %bytes, 0
  %result = call i32 (ptr, ...) @printf(ptr @.fmt.text, i32 %size, ptr %p)
  %n = sext i32 %result to i64
  ret i64 %n
fail:
  ret i64 -1
}
