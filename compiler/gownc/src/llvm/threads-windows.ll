; The Win64 thread entry point returns a DWORD. Releasing the handle
; immediately leaves the thread running independently of its caller.
declare ptr @CreateThread(ptr, i64, ptr, ptr, i32, ptr)
declare i32 @CloseHandle(ptr)

define internal void @task.start(ptr %run, ptr %packet) {
entry:
  %thread = call ptr @CreateThread(ptr null, i64 0, ptr %run, ptr %packet, i32 0, ptr null)
  %ok = icmp ne ptr %thread, null
  call void @buf.check(i1 %ok)
  %status = call i32 @CloseHandle(ptr %thread)
  %detached = icmp ne i32 %status, 0
  call void @buf.check(i1 %detached)
  ret void
}
