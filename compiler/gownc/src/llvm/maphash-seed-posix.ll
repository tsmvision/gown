; Gown desktop targets use the host entropy provider to initialize map seeds.
declare i32 @getentropy(ptr, i64)

define internal i64 @gown.internal.maphash.seedWord() {
entry:
  %p = alloca i64, align 8
  %err = call i32 @getentropy(ptr %p, i64 8)
  %ok = icmp eq i32 %err, 0
  br i1 %ok, label %done, label %error
error:
  call void @llvm.trap()
  unreachable
done:
  %result = load i64, ptr %p, align 8
  ret i64 %result
}
