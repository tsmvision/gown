; Ordinary channels have neither a parent reference nor timer metadata.
define internal ptr @time.parent(ptr %p) {
  ret ptr null
}
define internal void @time.observe(ptr %p) {
  ret void
}
define internal i64 @time.size(ptr %p, i64 %size) {
  ret i64 %size
}
