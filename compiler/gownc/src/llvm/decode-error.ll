; A zero target has no path. Paths in a matched error have static storage.
define internal %buf @gown.json.DecodeError.Path(ptr %owner) {
  %info = load ptr, ptr %owner, align 8
  %empty = icmp eq ptr %info, null
  br i1 %empty, label %zero, label %found
zero:
  ret %buf zeroinitializer
found:
  %path = load ptr, ptr %info, align 8
  %size = getelementptr { ptr, i64, i64 }, ptr %info, i32 0, i32 1
  %n = load i64, ptr %size, align 8
  %copy = call %buf @string.own(ptr %path, i64 %n)
  ret %buf %copy
}

define internal i64 @gown.json.DecodeError.Kind(ptr %owner) {
  %info = load ptr, ptr %owner, align 8
  %empty = icmp eq ptr %info, null
  br i1 %empty, label %zero, label %found
zero:
  ret i64 0
found:
  %addr = getelementptr { ptr, i64, i64 }, ptr %info, i32 0, i32 2
  %kind = load i64, ptr %addr, align 8
  ret i64 %kind
}
