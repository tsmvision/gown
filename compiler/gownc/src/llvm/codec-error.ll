; Keep the typed cause and an offset (or the offending byte for hex).
; Reserve zero for ordinary errors so a zero payload is stored as one.
define internal %error @gown.CODEC.corrupt(i64 %offset) {
  %message = insertvalue %error zeroinitializer, ptr CAUSE, 0
  %position = add i64 %offset, 1
  %result = insertvalue %error %message, i64 %position, 2
  ret %error %result
}

define internal i64 @gown.errors.As.CODEC(%error %err, ptr %target) {
  %cause = extractvalue %error %err, 0
  %match = icmp eq ptr %cause, CAUSE
  br i1 %match, label %found, label %miss
found:
  %position = extractvalue %error %err, 2
  %offset = sub i64 %position, 1
  store i64 %offset, ptr %target, align 8
  ret i64 1
miss:
  ret i64 0
}
