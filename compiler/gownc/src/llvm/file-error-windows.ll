; Copyright 2012 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/os/error_windows.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
declare i32 @_get_doserrno(ptr)
declare i32 @_set_doserrno(i32)

define internal ptr @file.cause(i32 %errno, ptr %fallback) {
entry:
  ; The CRT maps sharing violations and access denial to the same errno.
  ; Read the Windows cause before releasing any temporary path storage.
  %slot = alloca i32, align 4
  store i32 0, ptr %slot, align 4
  %status = call i32 @_get_doserrno(ptr %slot)
  %raw = load i32, ptr %slot, align 4
  %ok = icmp eq i32 %status, 0
  %cause = select i1 %ok, i32 %raw, i32 0
  switch i32 %cause, label %unknown [
    i32 0, label %crt
    i32 5, label %denied
    i32 2, label %missing
    i32 3, label %missing
    i32 80, label %present
    i32 183, label %present
  ]
crt:
  switch i32 %errno, label %unknown [
    i32 13, label %denied
    i32 2, label %missing
    i32 17, label %present
  ]
denied:
  ret ptr @.permission
missing:
  ret ptr @.not_found
present:
  ret ptr @.exists
unknown:
  ret ptr %fallback
}
