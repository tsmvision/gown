@.hex.plain = private constant [12 x i8] c"%s%sU+%04X\0A\00"
@.hex.ascii = private constant [17 x i8] c"%s%sU+%04X '%c'\0A\00"
@.hex.latin = private constant [19 x i8] c"%s%sU+%04X '%c%c'\0A\00"

; The tagged %#U format quotes printable Latin-1 values in UTF-8.
define internal void @hex.print(ptr %context, ptr %message, i64 %value) {
entry:
  %v = trunc i64 %value to i32
  %lo = icmp uge i32 %v, 32
  %hi = icmp ule i32 %v, 126
  %ascii = and i1 %lo, %hi
  br i1 %ascii, label %single, label %nonascii
single:
  call i32 (ptr, ...) @printf(ptr @.hex.ascii, ptr %context, ptr %message, i32 %v, i32 %v)
  ret void
nonascii:
  %visible = icmp uge i32 %v, 161
  %normal = icmp ne i32 %v, 173
  %latin = and i1 %visible, %normal
  br i1 %latin, label %double, label %plain
double:
  %upper = lshr i32 %v, 6
  %lead = or i32 %upper, 192
  %lower = and i32 %v, 63
  %tail = or i32 %lower, 128
  call i32 (ptr, ...) @printf(ptr @.hex.latin, ptr %context, ptr %message, i32 %v, i32 %lead, i32 %tail)
  ret void
plain:
  call i32 (ptr, ...) @printf(ptr @.hex.plain, ptr %context, ptr %message, i32 %v)
  ret void
}
