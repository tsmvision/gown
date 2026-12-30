; Read-only subranges expose initialized elements only. The capacity is the
; remaining reservation measured from the new base. The source owns all data.
define internal %buf @buf.slice(ptr %src, i64 %lo, i64 %hi, i64 %width) {
entry:
  %input = load %buf, ptr %src, align 8
  %len = extractvalue %buf %input, 1
  %ordered = icmp ule i64 %lo, %hi
  %fits = icmp ule i64 %hi, %len
  %ok = and i1 %ordered, %fits
  call void @buf.check(i1 %ok)
  %base = extractvalue %buf %input, 0
  %cap = extractvalue %buf %input, 2
  %offset = mul i64 %lo, %width
  %start = getelementptr i8, ptr %base, i64 %offset
  %count = sub i64 %hi, %lo
  %space = sub i64 %cap, %lo
  %a = insertvalue %buf zeroinitializer, ptr %start, 0
  %b = insertvalue %buf %a, i64 %count, 1
  %result = insertvalue %buf %b, i64 %space, 2
  ret %buf %result
}
