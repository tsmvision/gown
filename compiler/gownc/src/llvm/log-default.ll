; Each published prefix points to an immutable module string descriptor.
; Reading one pointer yields a stable byte sequence across concurrent calls.
@log.defaultFlags = internal global i64 3, align 8
@log.defaultPrefix = internal global ptr @log.emptyPrefix, align 8
@log.emptyPrefix = private constant %buf zeroinitializer, align 8
WRITE_DECL

define internal i64 @gown.internal.defaultFlags() {
  %f = load atomic i64, ptr @log.defaultFlags seq_cst, align 8
  ret i64 %f
}

define internal void @gown.internal.setDefaultFlags(i64 %f) {
  store atomic i64 %f, ptr @log.defaultFlags seq_cst, align 8
  ret void
}

define internal void @gown.log.SetPrefix(ptr %data) {
  store atomic ptr %data, ptr @log.defaultPrefix seq_cst, align 8
  ret void
}

define internal %buf @gown.internal.defaultPrefix() {
  %data = load atomic ptr, ptr @log.defaultPrefix seq_cst, align 8
  %s = call %buf @gown.log.copyPrefix(ptr %data)
  ret %buf %s
}

define internal i64 @gown.internal.standardError(ptr %src) {
  %bufval = load %buf, ptr %src, align 8
  %len = extractvalue %buf %bufval, 1
  %large = icmp ugt i64 %len, 2147483647
  br i1 %large, label %bad, label %send
send:
  %p = extractvalue %buf %bufval, 0
  WRITE_CALL
  ret i64 %n
bad:
  ret i64 -1
}
