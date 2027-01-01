@.positioned = private constant [10 x i8] c"%s%s%lld\0A\00"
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
  %position = extractvalue %error %err, 2
  %ordinary = icmp eq i64 %position, 0
  br i1 %ordinary, label %regular, label %located
located:
  %offset = sub i64 %position, 1
  ; CODEC_FORMAT
  call i32 (ptr, ...) @printf(ptr @.positioned, ptr %context, ptr %message, i64 %offset)
  ret void
regular:
  call i32 (ptr, ...) @printf(ptr @.messages, ptr %context, ptr %message)
  ret void
}
