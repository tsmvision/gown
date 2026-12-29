@.messages = private constant [6 x i8] c"%s%s\0A\00"
@.nil = private constant [6 x i8] c"<nil>\00"
@.no_prefix = private constant [1 x i8] zeroinitializer

define internal void @error.print(%error %err) {
  %cause = extractvalue %error %err, 0
  %prefix = extractvalue %error %err, 1
  %nil = icmp eq ptr %cause, null
  %plain = icmp eq ptr %prefix, null
  %message = select i1 %nil, ptr @.nil, ptr %cause
  %context = select i1 %plain, ptr @.no_prefix, ptr %prefix
  call i32 (ptr, ...) @printf(ptr @.messages, ptr %context, ptr %message)
  ret void
}
