; Literal string keys have stable module-local integer IDs. Each map owns
; alternating key and value words. No entry address can escape these helpers.
define internal i64 @map.find(ptr %owner, i64 %key) {
entry:
  %bufval = load %buf, ptr %owner, align 8
  %len = extractvalue %buf %bufval, 1
  %data = extractvalue %buf %bufval, 0
  br label %test
test:
  %i = phi i64 [ 0, %entry ], [ %next, %read ]
  %end = icmp eq i64 %i, %len
  br i1 %end, label %miss, label %read
read:
  %p = getelementptr i64, ptr %data, i64 %i
  %k = load i64, ptr %p, align 8
  %match = icmp eq i64 %k, %key
  %next = add i64 %i, 2
  br i1 %match, label %hit, label %test
hit:
  ret i64 %i
miss:
  ret i64 -1
}

define internal { i64, i64 } @map.get(ptr %owner, i64 %key) {
entry:
  %i = call i64 @map.find(ptr %owner, i64 %key)
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %miss, label %hit
miss:
  ret { i64, i64 } zeroinitializer
hit:
  %j = add i64 %i, 1
  %p = call ptr @buf.at(ptr %owner, i64 %j, i64 8)
  %v = load i64, ptr %p, align 8
  %pair = insertvalue { i64, i64 } { i64 0, i64 1 }, i64 %v, 0
  ret { i64, i64 } %pair
}

define internal void @map.set(ptr %owner, i64 %key, i64 %v) {
entry:
  %i = call i64 @map.find(ptr %owner, i64 %key)
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %insert, label %replace
insert:
  %old = load %buf, ptr %owner, align 8
  %first = call %buf @buf.append(%buf %old, i64 %key, i64 8)
  %both = call %buf @buf.append(%buf %first, i64 %v, i64 8)
  store %buf %both, ptr %owner, align 8
  ret void
replace:
  %j = add i64 %i, 1
  %p = call ptr @buf.at(ptr %owner, i64 %j, i64 8)
  store i64 %v, ptr %p, align 8
  ret void
}

; Fill the hole with the last entry. Deleting the last entry copies it to itself.
define internal void @map.delete(ptr %owner, i64 %key) {
entry:
  %i = call i64 @map.find(ptr %owner, i64 %key)
  %missing = icmp eq i64 %i, -1
  br i1 %missing, label %done, label %remove
remove:
  %length = getelementptr %buf, ptr %owner, i32 0, i32 1
  %n = load i64, ptr %length, align 8
  %last = sub i64 %n, 2
  %src = call ptr @buf.at(ptr %owner, i64 %last, i64 8)
  %dst = call ptr @buf.at(ptr %owner, i64 %i, i64 8)
  %pair = load [2 x i64], ptr %src, align 8
  store [2 x i64] %pair, ptr %dst, align 8
  store i64 %last, ptr %length, align 8
  br label %done
done:
  ret void
}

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
