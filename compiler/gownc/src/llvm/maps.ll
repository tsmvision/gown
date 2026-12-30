; Length counts live words. Spare capacity can contain deleted pairs.
define internal %buf @gown.maps.Clone(ptr %owner) {
entry:
  %source = load %buf, ptr %owner, align 8
  %len = extractvalue %buf %source, 1
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %zero, label %copy
zero:
  ret %buf zeroinitializer
copy:
  %clone = call %buf @buf.make(i64 %len, i64 %len, i64 8)
  %src = extractvalue %buf %source, 0
  %dst = extractvalue %buf %clone, 0
  %bytes = mul i64 %len, 8
  call void @llvm.memcpy.p0.p0.i64(ptr %dst, ptr %src, i64 %bytes, i1 false)
  ret %buf %clone
}

define internal i64 @map.same_value(i64 %x, i64 %y) {
  %eq = icmp eq i64 %x, %y
  %result = zext i1 %eq to i64
  ret i64 %result
}

define internal i64 @gown.maps.Equal(ptr %lhs, ptr %rhs) {
  %result = call i64 @gown.maps.EqualFunc(ptr %lhs, ptr %rhs, ptr @map.same_value)
  ret i64 %result
}

; An equal key count plus a match for every left key proves equality.
; map.get distinguishes a missing key from one whose value is zero.
define internal i64 @gown.maps.EqualFunc(ptr %lhs, ptr %rhs, ptr %equal) {
entry:
  %left = load %buf, ptr %lhs, align 8
  %right = load %buf, ptr %rhs, align 8
  %n = extractvalue %buf %left, 1
  %m = extractvalue %buf %right, 1
  %data = extractvalue %buf %left, 0
  %same = icmp eq i64 %n, %m
  br i1 %same, label %test, label %no
test:
  %i = phi i64 [ 0, %entry ], [ %next, %apply ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %yes, label %compare
compare:
  %p = getelementptr i64, ptr %data, i64 %i
  %pair = load [2 x i64], ptr %p, align 8
  %key = extractvalue [2 x i64] %pair, 0
  %x = extractvalue [2 x i64] %pair, 1
  %found = call { i64, i64 } @map.get(ptr %rhs, i64 %key)
  %y = extractvalue { i64, i64 } %found, 0
  %ok = extractvalue { i64, i64 } %found, 1
  %present = icmp ne i64 %ok, 0
  br i1 %present, label %apply, label %no
apply:
  %result = call i64 %equal(i64 %x, i64 %y)
  %match = icmp ne i64 %result, 0
  %next = add i64 %i, 2
  br i1 %match, label %test, label %no
yes:
  ret i64 1
no:
  ret i64 0
}

; The exclusive destination cannot alias the shared source. Resizing dst
; in map.set leaves the source data pointer valid throughout the loop.
define internal void @gown.maps.Copy(ptr %dst, ptr %src) {
entry:
  %source = load %buf, ptr %src, align 8
  %n = extractvalue %buf %source, 1
  %data = extractvalue %buf %source, 0
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %copy ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %done, label %copy
copy:
  %p = getelementptr i64, ptr %data, i64 %i
  %pair = load [2 x i64], ptr %p, align 8
  %key = extractvalue [2 x i64] %pair, 0
  %v = extractvalue [2 x i64] %pair, 1
  call void @map.set(ptr %dst, i64 %key, i64 %v)
  %next = add i64 %i, 2
  br label %test
done:
  ret void
}
