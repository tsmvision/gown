; Elapsed milliseconds since startup. Convert at the host boundary.
declare i64 @GetTickCount64()

define internal i64 @clock.now() {
entry:
  %ms = call i64 @GetTickCount64()
  %ns = mul i64 %ms, 1000000
  ret i64 %ns
}

; FILETIME counts 100 ns units from 1601-01-01 UTC on Windows.
declare void @GetSystemTimeAsFileTime(ptr)
define internal %instant @clock.wall(i64 %mono) {
  %filetime = alloca i64, align 8
  call void @GetSystemTimeAsFileTime(ptr %filetime)
  %units = load i64, ptr %filetime, align 8
  %whole = udiv i64 %units, 10000000
  %seconds = add i64 %whole, 50491123200
  %part = urem i64 %units, 10000000
  %ns = mul i64 %part, 100
  %out = call %instant @gown.time.compose(i64 %seconds, i64 %ns, i64 0, i64 -1, i64 %mono, i64 1)
  ret %instant %out
}
