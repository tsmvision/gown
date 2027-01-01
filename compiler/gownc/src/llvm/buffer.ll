; An owned buffer contains a data pointer, a length and a capacity in elements.
%buf = type { ptr, i64, i64 }
declare ptr @calloc(i64, i64)
declare ptr @realloc(ptr, i64)
declare void @free(ptr)
declare void @llvm.memmove.p0.p0.i64(ptr, ptr, i64, i1 immarg)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1 immarg)

define internal void @buf.check(i1 %ok) {
entry:
  br i1 %ok, label %pass, label %fail
fail:
  call void @llvm.trap()
  unreachable
pass:
  ret void
}

define internal %buf @buf.make(i64 %len, i64 %cap, i64 %width) {
entry:
  %fits = icmp ule i64 %cap, 1152921504606846975
  %valid = icmp ule i64 %len, %cap
  %ok = and i1 %fits, %valid
  call void @buf.check(i1 %ok)
  %empty = icmp eq i64 %cap, 0
  br i1 %empty, label %zero, label %allocate
zero:
  ret %buf zeroinitializer
allocate:
  %p = call ptr @calloc(i64 %cap, i64 %width)
  %alive = icmp ne ptr %p, null
  call void @buf.check(i1 %alive)
  %a = insertvalue %buf zeroinitializer, ptr %p, 0
  %b = insertvalue %buf %a, i64 %len, 1
  %c = insertvalue %buf %b, i64 %cap, 2
  ret %buf %c
}

define internal ptr @buf.at(ptr %owner, i64 %index, i64 %width) {
entry:
  %bufval = load %buf, ptr %owner, align 8
  %len = extractvalue %buf %bufval, 1
  %ok = icmp ult i64 %index, %len
  call void @buf.check(i1 %ok)
  %base = extractvalue %buf %bufval, 0
  %offset = mul i64 %index, %width
  %p = getelementptr i8, ptr %base, i64 %offset
  ret ptr %p
}

define internal void @buf.byte(ptr %p, i64 %v) {
entry:
  %ok = icmp ult i64 %v, 256
  call void @buf.check(i1 %ok)
  %b = trunc i64 %v to i8
  store i8 %b, ptr %p, align 1
  ret void
}

define internal %buf @buf.append(%buf %old, i64 %v, i64 %width) {
entry:
  %data = extractvalue %buf %old, 0
  %len = extractvalue %buf %old, 1
  %cap = extractvalue %buf %old, 2
  %full = icmp eq i64 %len, %cap
  br i1 %full, label %grow, label %write
grow:
  %fits = icmp ule i64 %cap, 576460752303423487
  br i1 %fits, label %resize, label %failed
resize:
  %twice = mul i64 %cap, 2
  %larger = add i64 %twice, 1
  %bytes = mul i64 %larger, %width
  %new = call ptr @realloc(ptr %data, i64 %bytes)
  %ok = icmp ne ptr %new, null
  br i1 %ok, label %write, label %failed
failed:
  ; append consumes the old descriptor. Failed resize preserves its
  ; storage, so release that allocation through the same provider.
  call void @buf.drop(%buf %old)
  call void @llvm.trap()
  unreachable
write:
  %ptr = phi ptr [ %data, %entry ], [ %new, %resize ]
  %capacity = phi i64 [ %cap, %entry ], [ %larger, %resize ]
  %offset = mul i64 %len, %width
  %dst = getelementptr i8, ptr %ptr, i64 %offset
  %short = icmp eq i64 %width, 1
  br i1 %short, label %byte, label %int
byte:
  call void @buf.byte(ptr %dst, i64 %v)
  br label %done
int:
  store i64 %v, ptr %dst, align 8
  br label %done
done:
  %size = add i64 %len, 1
  %a = insertvalue %buf zeroinitializer, ptr %ptr, 0
  %b = insertvalue %buf %a, i64 %size, 1
  %c = insertvalue %buf %b, i64 %capacity, 2
  ret %buf %c
}

define internal void @buf.drop(%buf %owner) {
entry:
  %ptr = extractvalue %buf %owner, 0
  %owned = icmp ne ptr %ptr, null
  br i1 %owned, label %release, label %done
release:
  call void @free(ptr %ptr)
  br label %done
done:
  ret void
}
