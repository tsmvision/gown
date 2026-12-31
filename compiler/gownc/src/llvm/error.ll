; Both pointers refer to immutable module literals. A nil status has no cause.
define internal %error @gown.errors.New(ptr %message, i64 %length) {
  %result = insertvalue %error zeroinitializer, ptr %message, 0
  ret %error %result
}

define internal i64 @gown.errors.Is(%error %a, %error %b) {
  %left = extractvalue %error %a, 0
  %right = extractvalue %error %b, 0
  %cause = icmp eq ptr %left, %right
  %x = extractvalue %error %a, 2
  %y = extractvalue %error %b, 2
  %position = icmp eq i64 %x, %y
  %same = and i1 %cause, %position
  %v = zext i1 %same to i64
  ret i64 %v
}

define internal %error @gown.fmt.Errorf(ptr %prefix, i64 %length, %error %err) {
  %cause = extractvalue %error %err, 0
  %nil = icmp eq ptr %cause, null
  %context = select i1 %nil, ptr null, ptr %prefix
  %result = insertvalue %error %err, ptr %context, 1
  ret %error %result
}
