; Integer slice operations transfer the existing owner. A shorter prefix
; preserves the backing allocation and Clip reduces the visible capacity.
define internal %buf @gown.internal.finishInts(%buf %s, i64 %length, i64 %clip) {
  %old = extractvalue %buf %s, 1
  %valid = icmp ule i64 %length, %old
  call void @buf.check(i1 %valid)
  %capacity = extractvalue %buf %s, 2
  %tight = icmp ne i64 %clip, 0
  %keep = select i1 %tight, i64 %length, i64 %capacity
  %a = insertvalue %buf %s, i64 %length, 1
  %b = insertvalue %buf %a, i64 %keep, 2
  ret %buf %b
}

define internal void @gown.internal.checkSlice(i64 %value) {
  %ok = icmp ne i64 %value, 0
  call void @buf.check(i1 %ok)
  ret void
}
