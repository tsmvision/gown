; The owner holds one reference. Each launched worker holds one more until
; its final cleanup. The owning slot never crosses the task boundary.
define internal ptr @gown.sync.begin(ptr %slot) {
entry:
  %old = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %old, null
  br i1 %empty, label %create, label %start
create:
  %memory = call %buf @buf.make(i64 1, i64 1, i64 8)
  %new = extractvalue %buf %memory, 0
  store i64 1, ptr %new, align 8
  store ptr %new, ptr %slot, align 8
  br label %start
start:
  %group = phi ptr [ %new, %create ], [ %old, %entry ]
  %before = atomicrmw add ptr %group, i64 1 acq_rel
  %valid = icmp ult i64 %before, 9223372036854775807
  call void @buf.check(i1 %valid)
  ret ptr %group
}

define internal void @group.release(ptr %group) {
entry:
  %nil = icmp eq ptr %group, null
  br i1 %nil, label %done, label %release
release:
  %before = atomicrmw sub ptr %group, i64 1 acq_rel
  %last = icmp eq i64 %before, 1
  br i1 %last, label %free, label %done
free:
  %mem = insertvalue %buf zeroinitializer, ptr %group, 0
  call void @buf.drop(%buf %mem)
  br label %done
done:
  ret void
}

define internal void @gown.sync.WaitGroup.Wait(ptr %slot) {
entry:
  %group = load ptr, ptr %slot, align 8
  %empty = icmp eq ptr %group, null
  br i1 %empty, label %done, label %check
check:
  %count = load atomic i64, ptr %group acquire, align 8
  %finished = icmp eq i64 %count, 1
  br i1 %finished, label %done, label %wait
wait:
  call i32 @HOST_YIELD()
  br label %check
done:
  ret void
}
