; A test DB holds the address of a statically checked Gown driver. The driver
; returns an owned string and an error, which travel together until Scan.
@.no_rows = private constant [13 x i8] c"sql: no rows\00"
@.no_driver = private constant [15 x i8] c"sql: no driver\00"

define internal ptr @gown.sql.OpenTest(ptr %driver) {
  ret ptr %driver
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
