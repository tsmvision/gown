; Elapsed milliseconds since startup. Convert at the host boundary.
declare i64 @GetTickCount64()

define internal i64 @clock.now() {
entry:
  %ms = call i64 @GetTickCount64()
  %ns = mul i64 %ms, 1000000
  ret i64 %ns
}
