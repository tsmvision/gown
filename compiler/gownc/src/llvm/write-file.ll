; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapt Create and File.Write from Go 1.27.5 src/os/file.go to a C stream.
; See scheduler/LICENSE and PATENTS.
@.create = private constant [4 x i8] c"w+b\00"
@.write = private constant [3 x i8] c"wb\00"
@.write_error = private constant [18 x i8] c"file write failed\00"
@.short_write = private constant [12 x i8] c"short write\00"
@.invalid_perm = private constant [25 x i8] c"invalid file permissions\00"
declare i64 @fwrite(ptr, i64, i64, ptr)
declare i32 @HOST_OPEN(ptr, i32, ...)
declare ptr @HOST_FDOPEN(i32, ptr)
declare i32 @HOST_CLOSE(i32)

define internal { ptr, %error } @gown.os.Open(ptr %path) {
  %v = call { ptr, %error } @file.open(ptr %path, ptr @.rb, i32 -1)
  ret { ptr, %error } %v
}

define internal { ptr, %error } @gown.os.Create(ptr %path) {
  %v = call { ptr, %error } @file.open(ptr %path, ptr @.create, i32 -1)
  ret { ptr, %error } %v
}

define internal { ptr, %error } @gown.os.openWrite(ptr %path, i64 %perm) {
  %valid = icmp ule i64 %perm, 511
  br i1 %valid, label %open, label %invalid
invalid:
  ret { ptr, %error } { ptr null, %error { ptr @.invalid_perm, ptr null, i64 0 } }
open:
  %mode = trunc i64 %perm to i32
  %v = call { ptr, %error } @file.open(ptr %path, ptr @.write, i32 %mode)
  ret { ptr, %error } %v
}

; Only a successful fdopen takes ownership of fd. Release it on failure.
define internal ptr @file.stream(ptr %path, ptr %mode, i32 %perm) {
entry:
  %stdio = icmp eq i32 %perm, -1
  br i1 %stdio, label %simple, label %create
simple:
  %stream = call ptr @fopen(ptr %path, ptr %mode)
  ret ptr %stream
create:
  HOST_PERMISSIONS
  %fd = call i32 (ptr, i32, ...) @HOST_OPEN(ptr %path, i32 HOST_FLAGS, i32 %permissions)
  %bad = icmp slt i32 %fd, 0
  br i1 %bad, label %failed, label %attach
attach:
  %file = call ptr @HOST_FDOPEN(i32 %fd, ptr %mode)
  %missing = icmp eq ptr %file, null
  br i1 %missing, label %release, label %done
release:
  %ep = call ptr @HOST_ERRNO()
  %reason = load i32, ptr %ep, align 4
  call i32 @HOST_CLOSE(i32 %fd)
  store i32 %reason, ptr %ep, align 4
  br label %failed
failed:
  ret ptr null
done:
  ret ptr %file
}

define internal { i64, %error } @gown.os.File.Write(ptr %owner, ptr %src) {
entry:
  %stream = load ptr, ptr %owner, align 8
  %inactive = icmp eq ptr %stream, null
  br i1 %inactive, label %failed, label %start
failed:
  ret { i64, %error } { i64 0, %error { ptr @.write_error, ptr null, i64 0 } }
start:
  %data = load %buf, ptr %src, align 8
  %length = extractvalue %buf %data, 1
  %empty = icmp eq i64 %length, 0
  br i1 %empty, label %zero, label %write
zero:
  ret { i64, %error } zeroinitializer
write:
  %p = extractvalue %buf %data, 0
  %count = call i64 @fwrite(ptr %p, i64 1, i64 %length, ptr %stream)
  %complete = icmp eq i64 %length, %count
  %status = call i32 @ferror(ptr %stream)
  %clean = icmp eq i32 %status, 0
  %short = select i1 %complete, ptr null, ptr @.short_write
  %errorptr = select i1 %clean, ptr %short, ptr @.write_error
  %r = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %result = insertvalue { i64, %error } %r, ptr %errorptr, 1, 0
  ret { i64, %error } %result
}
