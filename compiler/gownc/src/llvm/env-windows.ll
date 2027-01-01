; Windows exposes environment keys, values and temporary paths as UTF-16.
; Reject invalid encodings and never treat a larger second size as data.
declare i32 @MultiByteToWideChar(i32, i32, ptr, i32, ptr, i32)
declare i32 @WideCharToMultiByte(i32, i32, ptr, i32, ptr, i32, ptr, ptr)
declare i32 @GetEnvironmentVariableW(ptr, ptr, i32)
declare i32 @GetTempPathW(i32, ptr)

define internal i32 @env.read(ptr %key, ptr %bufptr, i32 %count) {
  %temp = icmp eq ptr %key, null
  br i1 %temp, label %path, label %env
path:
  %n = call i32 @GetTempPathW(i32 %count, ptr %bufptr)
  ret i32 %n
env:
  %size = call i32 @GetEnvironmentVariableW(ptr %key, ptr %bufptr, i32 %count)
  ret i32 %size
}

define internal { %buf, i64 } @gown.internal.rawEnv(ptr %key) {
entry:
  %text = load %buf, ptr %key, align 8
  %size = extractvalue %buf %text, 1
  %temp = icmp eq i64 %size, 0
  br i1 %temp, label %query, label %check
check:
  %fits = icmp ule i64 %size, 131068
  br i1 %fits, label %name, label %missing
name:
  %n = trunc i64 %size to i32
  %src = extractvalue %buf %text, 0
  %needed = call i32 @MultiByteToWideChar(i32 65001, i32 8, ptr %src, i32 %n, ptr null, i32 0)
  %valid = icmp sgt i32 %needed, 0
  br i1 %valid, label %convert, label %missing
convert:
  %wide = zext i32 %needed to i64
  %cap = add i64 %wide, 1
  %keybuf = call %buf @buf.make(i64 %wide, i64 %cap, i64 2)
  %dest = extractvalue %buf %keybuf, 0
  %out = call i32 @MultiByteToWideChar(i32 65001, i32 8, ptr %src, i32 %n, ptr %dest, i32 %needed)
  %converted = icmp eq i32 %out, %needed
  br i1 %converted, label %query, label %badkey
badkey:
  call void @buf.drop(%buf %keybuf)
  br label %missing
query:
  %storage = phi %buf [ zeroinitializer, %entry ], [ %keybuf, %convert ]
  %nameptr = extractvalue %buf %storage, 0
  %count = call i32 @env.read(ptr %nameptr, ptr null, i32 0)
  %positive = icmp sgt i32 %count, 0
  br i1 %positive, label %fetch, label %absent
absent:
  call void @buf.drop(%buf %storage)
  br label %missing
fetch:
  %space = zext i32 %count to i64
  %value = call %buf @buf.make(i64 %space, i64 %space, i64 2)
  %ptr = extractvalue %buf %value, 0
  %got = call i32 @env.read(ptr %nameptr, ptr %ptr, i32 %count)
  call void @buf.drop(%buf %storage)
  %inside = icmp ult i32 %got, %count
  br i1 %inside, label %checkempty, label %badvalue
checkempty:
  %empty = icmp eq i32 %got, 0
  br i1 %empty, label %zero, label %measure
zero:
  call void @buf.drop(%buf %value)
  %justnull = icmp eq i32 %count, 1
  %isenv = xor i1 %temp, true
  %exists = and i1 %justnull, %isenv
  %flag = zext i1 %exists to i64
  %blank = insertvalue { %buf, i64 } zeroinitializer, i64 %flag, 1
  ret { %buf, i64 } %blank
measure:
  %bytes = call i32 @WideCharToMultiByte(i32 65001, i32 128, ptr %ptr, i32 %got, ptr null, i32 0, ptr null, ptr null)
  %enough = icmp sgt i32 %bytes, 0
  br i1 %enough, label %encode, label %badvalue
badvalue:
  call void @buf.drop(%buf %value)
  br label %missing
encode:
  %length = zext i32 %bytes to i64
  %result = call %buf @buf.make(i64 %length, i64 %length, i64 1)
  %raw = extractvalue %buf %result, 0
  %written = call i32 @WideCharToMultiByte(i32 65001, i32 128, ptr %ptr, i32 %got, ptr %raw, i32 %bytes, ptr null, ptr null)
  call void @buf.drop(%buf %value)
  %ok = icmp eq i32 %written, %bytes
  br i1 %ok, label %found, label %invalid
invalid:
  call void @buf.drop(%buf %result)
  br label %missing
found:
  %a = insertvalue { %buf, i64 } zeroinitializer, %buf %result, 0
  %pair = insertvalue { %buf, i64 } %a, i64 1, 1
  ret { %buf, i64 } %pair
missing:
  ret { %buf, i64 } zeroinitializer
}
