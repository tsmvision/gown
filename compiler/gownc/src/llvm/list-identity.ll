; Each lifetime of a list needs a distinct identity, even after a move or
; a fresh initialization in the same slot. Only uniqueness needs ordering.
@list.nextID = internal global i64 1, align 8

define internal i64 @gown.internal.list.newIdentity() {
entry:
  %id = atomicrmw add ptr @list.nextID, i64 1 monotonic, align 8
  %valid = icmp ne i64 %id, 0
  br i1 %valid, label %done, label %exhausted
exhausted:
  call void @llvm.trap()
  unreachable
done:
  ret i64 %id
}
