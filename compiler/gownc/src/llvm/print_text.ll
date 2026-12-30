; A borrowed substring can end before the owner's terminator.
declare i32 @putchar(i32)

define internal void @string.print(ptr %source) {
entry:
  %s = load %buf, ptr %source, align 8
  %len = extractvalue %buf %s, 1
  %cap = extractvalue %buf %s, 2
  %data = call ptr @string.data(ptr %source)
  %terminated = icmp ugt i64 %cap, %len
  br i1 %terminated, label %whole, label %test
whole:
  call i32 @puts(ptr %data)
  ret void
test:
  %i = phi i64 [ 0, %entry ], [ %next, %print ]
  %done = icmp eq i64 %i, %len
  br i1 %done, label %newline, label %print
print:
  %at = getelementptr i8, ptr %data, i64 %i
  %byte = load i8, ptr %at, align 1
  %value = zext i8 %byte to i32
  call i32 @putchar(i32 %value)
  %next = add i64 %i, 1
  br label %test
newline:
  call i32 @putchar(i32 10)
  ret void
}
