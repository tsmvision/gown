; Borrow checking requires distinct owners. Both descriptors remain unchanged.
define internal i64 @buf.copy(ptr %dst, ptr %src, i64 %width) {
entry:
  %d = load %buf, ptr %dst, align 8
  %s = load %buf, ptr %src, align 8
  %dn = extractvalue %buf %d, 1
  %sn = extractvalue %buf %s, 1
  %short = icmp ult i64 %dn, %sn
  %n = select i1 %short, i64 %dn, i64 %sn
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %done, label %write
write:
  %to = extractvalue %buf %d, 0
  %from = extractvalue %buf %s, 0
  %bytes = mul i64 %n, %width
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %from, i64 %bytes, i1 false)
  br label %done
done:
  ret i64 %n
}

define internal i64 @gown.internal.copyInt(ptr %dst, ptr %src) {
  %n = call i64 @buf.copy(ptr %dst, ptr %src, i64 8)
  ret i64 %n
}

define internal i64 @gown.internal.copyByte(ptr %dst, ptr %src) {
  %n = call i64 @buf.copy(ptr %dst, ptr %src, i64 1)
  ret i64 %n
}
