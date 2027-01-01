; Copyright 2021 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style license.
; Adapted from go1.27.5 src/maps/maps.go. See scheduler/LICENSE and PATENTS.
; Walk backward. Erase fills the vacated cell from a suffix that has
; already been tested, so each predicate runs exactly once.
define internal void @gown.maps.DeleteFuncKEY_SUFFIX(ptr %owner, ptr %remove) {
entry:
  %desc = load %buf, ptr %owner, align 8
  %data = extractvalue %buf %desc, 0
  %n = extractvalue %buf %desc, 1
  br label %test
test:
  %end = phi i64 [ %n, %entry ], [ %i, %visit ], [ %i, %erase ]
  %done = icmp eq i64 %end, 0
  br i1 %done, label %finish, label %visit
visit:
  %i = sub i64 %end, 1
  %cell = call ptr @map.cell(ptr %data, i64 %i, i64 COUNT_STRIDE)
  %key = load %buf, ptr %cell, align 8
  %word = extractvalue %buf %key, 1
  %item = getelementptr %buf, ptr %cell, i64 1
  %value = load i64, ptr %item, align 8
  %discard = call PREDICATE_RESULT %remove(KEY_VALUE, i64 %value)
  br i1 %discard, label %erase, label %test
erase:
  call void @map.erase(ptr %owner, i64 %i, i64 COUNT_STRIDE)
  br label %test
finish:
  ret void
}
