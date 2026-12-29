; Freestanding code-generation probes only. Never execute device writes here.
define i32 @add_one(i32 %x) {
entry:
  %y = add i32 %x, 1
  ret i32 %y
}

define void @write_register(ptr %address, i32 %value) {
entry:
  store volatile i32 %value, ptr %address, align 4
  ret void
}

define i64 @divide_u64(i64 %n, i64 %d) {
entry:
  %q = udiv i64 %n, %d
  ret i64 %q
}
