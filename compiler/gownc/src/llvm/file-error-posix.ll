; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/os/error_posix.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
define internal ptr @file.cause(i32 %errno, ptr %fallback) {
  switch i32 %errno, label %unknown [
    i32 1, label %denied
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
