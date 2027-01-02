; A structural error has a stable, private cause per reason. Zero is
; reserved for an unassigned StructuralError. No input controls pointers.
define internal %error @gown.bzip2.corrupt(i64 %reason) {
  %in = icmp ult i64 %reason, COUNT
  %index = select i1 %in, i64 %reason, i64 0
  %entry = getelementptr [COUNT x { ptr, i64 }], ptr @bzip2.messages, i64 0, i64 %index
  %msg = load ptr, ptr %entry
  %status = insertvalue %error zeroinitializer, ptr %msg, 0
  ret %error %status
}

define internal i64 @gown.errors.As.bzip2(%error %status, ptr %dst) {
entry:
  %msg = extractvalue %error %status, 0
  br label %loop
loop:
  %i = phi i64 [ 1, %entry ], [ %next, %miss ]
  %slot = getelementptr [COUNT x { ptr, i64 }], ptr @bzip2.messages, i64 0, i64 %i
  %cause = load ptr, ptr %slot
  %match = icmp eq ptr %msg, %cause
  br i1 %match, label %found, label %miss
miss:
  %next = add i64 %i, 1
  %more = icmp ult i64 %next, COUNT
  br i1 %more, label %loop, label %end
found:
  store i64 %i, ptr %dst
  ret i64 1
end:
  ret i64 0
}

define internal %buf @gown.bzip2.StructuralError.Error(i64 %reason) {
  %in = icmp ult i64 %reason, COUNT
  %index = select i1 %in, i64 %reason, i64 0
  %slot = getelementptr [COUNT x { ptr, i64 }], ptr @bzip2.messages, i64 0, i64 %index
  %entry = load { ptr, i64 }, ptr %slot
  %msg = extractvalue { ptr, i64 } %entry, 0
  %size = extractvalue { ptr, i64 } %entry, 1
  %s = call %buf @string.own(ptr %msg, i64 %size)
  ret %buf %s
}
