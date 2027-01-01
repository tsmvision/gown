; The Windows universal CRT provides a 32-bit word per call.
declare i32 @rand_s(ptr)

define internal i64 @gown.internal.maphash.seedWord() {
entry:
  %p = alloca i64, align 8
  %q = getelementptr i32, ptr %p, i32 1
  %first = call i32 @rand_s(ptr %p)
  %last = call i32 @rand_s(ptr %q)
  %err = or i32 %first, %last
  %ok = icmp eq i32 %err, 0
  br i1 %ok, label %done, label %error
error:
  call void @llvm.trap()
  unreachable
done:
  %result = load i64, ptr %p, align 8
  ret i64 %result
}
