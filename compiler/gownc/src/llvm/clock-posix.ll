; Desktop timespec uses two 64-bit fields.
declare i32 @clock_gettime(i32, ptr)

define internal i64 @clock.now() {
entry:
  %ts = alloca [2 x i64], align 8
  %rc = call i32 @clock_gettime(i32 MONOTONIC, ptr %ts)
  %valid = icmp eq i32 %rc, 0
  call void @buf.check(i1 %valid)
  %seconds = load i64, ptr %ts, align 8
  %fraction = getelementptr i64, ptr %ts, i64 1
  %ns = load i64, ptr %fraction, align 8
  %base = mul i64 %seconds, 1000000000
  %result = add i64 %base, %ns
  ret i64 %result
}
