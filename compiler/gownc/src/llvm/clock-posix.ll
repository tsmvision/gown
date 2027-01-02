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

; CLOCK_REALTIME is zero on the supported Unix hosts.
define internal %instant @clock.wall(i64 %mono) {
  %ts = alloca [2 x i64], align 8
  %rc = call i32 @clock_gettime(i32 0, ptr %ts)
  %valid = icmp eq i32 %rc, 0
  call void @buf.check(i1 %valid)
  %unix = load i64, ptr %ts, align 8
  %seconds = add i64 %unix, 62135596800
  %fraction = getelementptr i64, ptr %ts, i64 1
  %ns = load i64, ptr %fraction, align 8
  %out = call %instant @gown.time.compose(i64 %seconds, i64 %ns, i64 0, i64 -1, i64 %mono, i64 1)
  ret %instant %out
}

; The LP64 tm on the supported Unix hosts has nine ints followed by a
; signed offset and an abbreviation pointer. Copy the name immediately.
%host.tm = type { [9 x i32], i64, ptr }
declare ptr @localtime_r(ptr, ptr)
define internal { i64, i64, i64, i64, i64, i64, i64, i64 } @gown.time.hostZone(i64 %unix) {
entry:
  %seconds = alloca i64, align 8
  store i64 %unix, ptr %seconds, align 8
  %tm = alloca %host.tm, align 8
  %local = call ptr @localtime_r(ptr %seconds, ptr %tm)
  %ok = icmp ne ptr %local, null
  br i1 %ok, label %read, label %utc
utc:
  ret { i64, i64, i64, i64, i64, i64, i64, i64 } zeroinitializer
read:
  %offp = getelementptr %host.tm, ptr %tm, i32 0, i32 1
  %offset = load i64, ptr %offp, align 8
  %dstp = getelementptr %host.tm, ptr %tm, i32 0, i32 0, i32 8
  %dst = load i32, ptr %dstp, align 4
  %flag = sext i32 %dst to i64
  %base = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } zeroinitializer, i64 %offset, 0
  %out = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %base, i64 %flag, 7
  %namep = getelementptr %host.tm, ptr %tm, i32 0, i32 2
  %name = load ptr, ptr %namep, align 8
  %missing = icmp eq ptr %name, null
  br i1 %missing, label %unnamed, label %scan
scan:
  %i = phi i64 [ 0, %read ], [ %next, %pack ]
  %code = phi i64 [ 0, %read ], [ %updated, %pack ]
  %p = getelementptr i8, ptr %name, i64 %i
  %b = load i8, ptr %p, align 1
  %end = icmp eq i8 %b, 0
  br i1 %end, label %finish, label %check
check:
  %delta = sub i8 %b, 32
  %ascii = icmp ult i8 %delta, 95
  %room = icmp ult i64 %i, 7
  %keep = and i1 %ascii, %room
  br i1 %keep, label %pack, label %unnamed
pack:
  %shift = mul i64 %i, 8
  %letter = zext i8 %b to i64
  %word = shl i64 %letter, %shift
  %updated = or i64 %word, %code
  %next = add i64 %i, 1
  br label %scan
unnamed:
  %empty = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out, i64 -2, 1
  ret { i64, i64, i64, i64, i64, i64, i64, i64 } %empty
finish:
  %result = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out, i64 %code, 1
  ret { i64, i64, i64, i64, i64, i64, i64, i64 } %result
}
