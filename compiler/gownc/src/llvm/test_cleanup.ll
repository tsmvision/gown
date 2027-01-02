; A Cleanup callback owns an ordinary zero-result once function. Transfer
; its reference into the private, move-only test state. Only the compiler
; can construct these calls. The TB descriptor borrows this same T.
define internal void @gown.internal.testing.push(ptr %state, ptr %object) {
  %handle = ptrtoint ptr %object to i64
  call void @gown.testing.saveCleanup(ptr %state, i64 %handle)
  ret void
}

define internal void @gown.internal.testing.pushTB(ptr %tb, ptr %object) {
  %state = load ptr, ptr %tb, align 8
  call void @gown.internal.testing.push(ptr %state, ptr %object)
  ret void
}

define internal void @gown.internal.testing.invokeCleanup(i64 %handle) {
  %object = inttoptr i64 %handle to ptr
  %slot = alloca ptr, align 8
  store ptr %object, ptr %slot, align 8
  %invoke = call ptr @once.function(ptr %slot)
  call void %invoke(ptr %slot)
  call void @once.release(ptr %object)
  ret void
}
