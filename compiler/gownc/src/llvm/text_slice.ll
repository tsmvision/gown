; Gown strings are valid UTF-8. Bounds are checked before accessing a byte.
define internal void @string.boundary(ptr %base, i64 %len, i64 %pos) {
entry:
  %end = icmp eq i64 %pos, %len
  br i1 %end, label %done, label %inspect
inspect:
  %addr = getelementptr i8, ptr %base, i64 %pos
  %byte = load i8, ptr %addr, align 1
  %prefix = and i8 %byte, 192
  %ok = icmp ne i8 %prefix, 128
  call void @buf.check(i1 %ok)
  br label %done
done:
  ret void
}

define internal %buf @string.slice(ptr %src, i64 %lo, i64 %hi) {
entry:
  %view = call %buf @buf.slice(ptr %src, i64 %lo, i64 %hi, i64 1)
  %input = load %buf, ptr %src, align 8
  %base = extractvalue %buf %input, 0
  %len = extractvalue %buf %input, 1
  call void @string.boundary(ptr %base, i64 %len, i64 %lo)
  call void @string.boundary(ptr %base, i64 %len, i64 %hi)
  ; Only a suffix inherits the source's trailing NUL, if present.
  %suffix = icmp eq i64 %hi, %len
  %n = extractvalue %buf %view, 1
  %cap = extractvalue %buf %view, 2
  %available = select i1 %suffix, i64 %cap, i64 %n
  %result = insertvalue %buf %view, i64 %available, 2
  ret %buf %result
}
