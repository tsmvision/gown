; pthread_t occupies one machine word on the supported desktop hosts.
declare i32 @pthread_create(ptr, ptr, ptr, ptr)
declare i32 @pthread_detach(ptr)

define internal void @task.start(ptr %run, ptr %packet) {
entry:
  %thread = alloca ptr, align 8
  %rc = call i32 @pthread_create(ptr %thread, ptr null, ptr %run, ptr %packet)
  %ok = icmp eq i32 %rc, 0
  call void @buf.check(i1 %ok)
  %id = load ptr, ptr %thread, align 8
  %status = call i32 @pthread_detach(ptr %id)
  %detached = icmp eq i32 %status, 0
  call void @buf.check(i1 %detached)
  ret void
}
