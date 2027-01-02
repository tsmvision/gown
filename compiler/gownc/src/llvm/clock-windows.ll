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

; GetTimeZoneInformation, with the same abbreviation rule as go1.0.1
; src/pkg/time/zoneinfo_windows.go. Copyright 2009 The Go Authors.
; See upstream/go1.0.1/LICENSE and PATENTS.
%host.tzi = type { i32, [32 x i16], [8 x i16], i32, [32 x i16], [8 x i16], i32 }
declare i32 @GetTimeZoneInformation(ptr)

define internal i64 @time.abbrev(ptr %name) {
entry:
  br label %scan
scan:
  %i = phi i64 [ 0, %entry ], [ %next, %step ]
  %code = phi i64 [ 0, %entry ], [ %result, %step ]
  %shift = phi i64 [ 0, %entry ], [ %pos, %step ]
  %p = getelementptr i16, ptr %name, i64 %i
  %c = load i16, ptr %p, align 2
  %zero = icmp eq i16 %c, 0
  br i1 %zero, label %done, label %check
check:
  %delta = sub i16 %c, 65
  %upper = icmp ult i16 %delta, 26
  br i1 %upper, label %letter, label %step
letter:
  %full = icmp eq i64 %shift, 56
  br i1 %full, label %unnamed, label %pack
pack:
  %b = zext i16 %c to i64
  %word = shl i64 %b, %shift
  %new = or i64 %word, %code
  %more = add i64 %shift, 8
  br label %step
step:
  %result = phi i64 [ %code, %check ], [ %new, %pack ]
  %pos = phi i64 [ %shift, %check ], [ %more, %pack ]
  %next = add i64 %i, 1
  %stop = icmp eq i64 %next, 32
  br i1 %stop, label %done, label %scan
unnamed:
  ret i64 -2
done:
  %text = phi i64 [ %code, %scan ], [ %result, %step ]
  %empty = icmp eq i64 %text, 0
  %value = select i1 %empty, i64 -2, i64 %text
  ret i64 %value
}

; Store the six calendar fields of a recurring SYSTEMTIME transition
; without relying on the byte order of the native structure.
define internal i64 @time.rule(ptr %date) {
entry:
  br label %field
field:
  %i = phi i64 [ 1, %entry ], [ %next, %field ]
  %shift = phi i64 [ 0, %entry ], [ %pos, %field ]
  %code = phi i64 [ 0, %entry ], [ %combined, %field ]
  %p = getelementptr i16, ptr %date, i64 %i
  %c = load i16, ptr %p, align 2
  %b = zext i16 %c to i64
  %word = shl i64 %b, %shift
  %combined = or i64 %code, %word
  %pos = add i64 %shift, 8
  %next = add i64 %i, 1
  %last = icmp eq i64 %next, 7
  br i1 %last, label %done, label %field
done:
  ret i64 %combined
}

define internal { i64, i64, i64, i64, i64, i64, i64, i64 } @gown.time.hostZone(i64 %unix) {
entry:
  %tzi = alloca %host.tzi, align 4
  %status = call i32 @GetTimeZoneInformation(ptr %tzi)
  %bad = icmp eq i32 %status, -1
  br i1 %bad, label %utc, label %read
utc:
  ret { i64, i64, i64, i64, i64, i64, i64, i64 } zeroinitializer
read:
  %p0 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 0
  %bias0 = load i32, ptr %p0, align 4
  %mins0 = sext i32 %bias0 to i64
  %base = mul i64 %mins0, -60
  %out0 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } zeroinitializer, i64 %base, 0
  %p1 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 1
  %standard = call i64 @time.abbrev(ptr %p1)
  %out1 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out0, i64 %standard, 1
  %p2 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 2
  %endRule = call i64 @time.rule(ptr %p2)
  %out2 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out1, i64 %endRule, 2
  %p3 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 3
  %bias3 = load i32, ptr %p3, align 4
  %mins3 = sext i32 %bias3 to i64
  %stdBias = mul i64 %mins3, -60
  %out3 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out2, i64 %stdBias, 3
  %p4 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 4
  %daylight = call i64 @time.abbrev(ptr %p4)
  %out4 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out3, i64 %daylight, 4
  %p5 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 5
  %startRule = call i64 @time.rule(ptr %p5)
  %out5 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out4, i64 %startRule, 5
  %p6 = getelementptr %host.tzi, ptr %tzi, i32 0, i32 6
  %bias6 = load i32, ptr %p6, align 4
  %mins6 = sext i32 %bias6 to i64
  %dstBias = mul i64 %mins6, -60
  %out6 = insertvalue { i64, i64, i64, i64, i64, i64, i64, i64 } %out5, i64 %dstBias, 6
  ret { i64, i64, i64, i64, i64, i64, i64, i64 } %out6
}
