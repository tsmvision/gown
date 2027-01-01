; Copy both the exact key view and the host's value before returning.
; Environment bytes are validated by os.LookupEnv before becoming text.
declare ptr @getenv(ptr)
declare i64 @strlen(ptr)

define internal { %buf, i64 } @gown.internal.rawEnv(ptr %key) {
  %name = call %buf @gown.internal.decodedText(ptr %key)
  %p = extractvalue %buf %name, 0
  %raw = call ptr @getenv(ptr %p)
  call void @buf.drop(%buf %name)
  %missing = icmp eq ptr %raw, null
  br i1 %missing, label %absent, label %copy
copy:
  %size = call i64 @strlen(ptr %raw)
  %data = call %buf @string.own(ptr %raw, i64 %size)
  %a = insertvalue { %buf, i64 } zeroinitializer, %buf %data, 0
  %pair = insertvalue { %buf, i64 } %a, i64 1, 1
  ret { %buf, i64 } %pair
absent:
  ret { %buf, i64 } zeroinitializer
}
