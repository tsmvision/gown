; Each executed nested registration owns one allocation. The first three
; fields are common to every packet: next link, entry point and static depth.
%defer.link = type { ptr, ptr, i64 }

define internal ptr @defer.push(ptr %stack, i64 %size, ptr %entry, i64 %level) {
start:
  %memory = call %buf @buf.make(i64 %size, i64 %size, i64 1)
  %packet = extractvalue %buf %memory, 0
  %prev = load ptr, ptr %stack, align 8
  %run = getelementptr %defer.link, ptr %packet, i32 0, i32 1
  %depth = getelementptr %defer.link, ptr %packet, i32 0, i32 2
  store ptr %prev, ptr %packet, align 8
  store ptr %entry, ptr %run, align 8
  store i64 %level, ptr %depth, align 8
  store ptr %packet, ptr %stack, align 8
  ret ptr %packet
}

define internal void @defer.drain(ptr %stack, i64 %until) {
entry:
  br label %loop
loop:
  %packet = load ptr, ptr %stack, align 8
  %empty = icmp eq ptr %packet, null
  br i1 %empty, label %done, label %check
check:
  %depth = getelementptr %defer.link, ptr %packet, i32 0, i32 2
  %level = load i64, ptr %depth, align 8
  %due = icmp uge i64 %level, %until
  br i1 %due, label %pop, label %done
pop:
  %prev = load ptr, ptr %packet, align 8
  store ptr %prev, ptr %stack, align 8
  %run = getelementptr %defer.link, ptr %packet, i32 0, i32 1
  %callback = load ptr, ptr %run, align 8
  call void %callback(ptr %packet)
  %memory = insertvalue %buf zeroinitializer, ptr %packet, 0
  call void @buf.drop(%buf %memory)
  br label %loop
done:
  ret void
}
