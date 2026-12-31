; Copyright 2011 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Exec adapts go1.0.1 src/pkg/database/sql/sql.go and convert.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; A test DB holds two checked code pointers for query and command calls.
@.no_rows = private constant [13 x i8] c"sql: no rows\00"
@.no_driver = private constant [15 x i8] c"sql: no driver\00"

define internal { ptr, ptr } @gown.sql.OpenTest(ptr %driver) {
  %db = insertvalue { ptr, ptr } zeroinitializer, ptr %driver, 0
  ret { ptr, ptr } %db
}

define internal { ptr, ptr } @gown.sql.OpenTest.exec(ptr %driver, ptr %exec) {
  %db = insertvalue { ptr, ptr } zeroinitializer, ptr %driver, 0
  %both = insertvalue { ptr, ptr } %db, ptr %exec, 1
  ret { ptr, ptr } %both
}

define internal %error @gown.sql.checkArgument(%error %earlier, i64 %value, ptr %message, i64 %length) {
  %prior = extractvalue %error %earlier, 0
  %clear = icmp eq ptr %prior, null
  %high = icmp slt i64 %value, 0
  %first = and i1 %clear, %high
  %problem = insertvalue %error zeroinitializer, ptr %message, 0
  %result = select i1 %first, %error %problem, %error %earlier
  ret %error %result
}

define internal { { i64, i64, %error }, %error } @gown.sql.DB.Exec(ptr %db, ptr %query, %buf %args, %error %conversion) {
entry:
  %reason = extractvalue %error %conversion, 0
  %ready = icmp eq ptr %reason, null
  br i1 %ready, label %lookup, label %finish
lookup:
  %slot = getelementptr { ptr, ptr }, ptr %db, i32 0, i32 1
  %driver = load ptr, ptr %slot, align 8
  %missing = icmp eq ptr %driver, null
  br i1 %missing, label %finish, label %invoke
invoke:
  %input = alloca %buf, align 8
  store %buf %args, ptr %input, align 8
  %response = call { i64, i64, %error } %driver(ptr %query, ptr %input)
  %status = extractvalue { i64, i64, %error } %response, 2
  %cause = extractvalue %error %status, 0
  %ok = icmp eq ptr %cause, null
  %selected = select i1 %ok, { i64, i64, %error } %response, { i64, i64, %error } zeroinitializer
  br label %finish
finish:
  %err = phi %error [ %conversion, %entry ], [ { ptr @.no_driver, ptr null, i64 0 }, %lookup ], [ %status, %invoke ]
  %values = phi { i64, i64, %error } [ zeroinitializer, %entry ], [ zeroinitializer, %lookup ], [ %selected, %invoke ]
  call void @buf.drop(%buf %args)
  %result = insertvalue { i64, i64, %error } %values, %error %err, 2
  %pair = insertvalue { { i64, i64, %error }, %error } zeroinitializer, { i64, i64, %error } %result, 0
  %output = insertvalue { { i64, i64, %error }, %error } %pair, %error %err, 1
  ret { { i64, i64, %error }, %error } %output
}

define internal { i64, %error } @gown.sql.Result.LastInsertId(ptr %result) {
  %id = load i64, ptr %result, align 8
  %slot = getelementptr { i64, i64, %error }, ptr %result, i32 0, i32 2
  %err = load %error, ptr %slot, align 8
  %first = insertvalue { i64, %error } zeroinitializer, i64 %id, 0
  %pair = insertvalue { i64, %error } %first, %error %err, 1
  ret { i64, %error } %pair
}

define internal { i64, %error } @gown.sql.Result.RowsAffected(ptr %result) {
  %index = getelementptr { i64, i64, %error }, ptr %result, i32 0, i32 1
  %rows = load i64, ptr %index, align 8
  %slot = getelementptr { i64, i64, %error }, ptr %result, i32 0, i32 2
  %err = load %error, ptr %slot, align 8
  %first = insertvalue { i64, %error } zeroinitializer, i64 %rows, 0
  %pair = insertvalue { i64, %error } %first, %error %err, 1
  ret { i64, %error } %pair
}

define internal { %buf, %error } @gown.sql.DB.QueryRowContext(ptr %db, ptr %context, ptr %query, i64 %id) {
entry:
  %driver = load ptr, ptr %db, align 8
  %missing = icmp eq ptr %driver, null
  br i1 %missing, label %fail, label %invoke
fail:
  ret { %buf, %error } { %buf zeroinitializer, %error { ptr @.no_driver, ptr null, i64 0 } }
invoke:
  %row = call { %buf, %error } %driver(ptr %context, ptr %query, i64 %id)
  ret { %buf, %error } %row
}

define internal %error @gown.sql.Row.Scan({ %buf, %error } %row, ptr %destination) {
entry:
  %value = extractvalue { %buf, %error } %row, 0
  %err = extractvalue { %buf, %error } %row, 1
  %cause = extractvalue %error %err, 0
  %ok = icmp eq ptr %cause, null
  br i1 %ok, label %replace, label %discard
replace:
  %previous = load %buf, ptr %destination, align 8
  call void @buf.drop(%buf %previous)
  store %buf %value, ptr %destination, align 8
  ret %error zeroinitializer
discard:
  call void @buf.drop(%buf %value)
  ret %error %err
}
