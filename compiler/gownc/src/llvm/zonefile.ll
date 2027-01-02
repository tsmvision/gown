; The program and every published task own a share of the zone table.
; Entries are immutable after publication. A positive 31-bit ID and a
; 32-bit byte offset fit in one location word without exposing a pointer.
@tz.users = internal global i64 1, align 8
@tz.buckets = internal global [256 x ptr] zeroinitializer, align 8
%tz.node = type { ptr, i64, i64 }

define internal void @tz.retain() {
  %old = atomicrmw add ptr @tz.users, i64 1 monotonic
  ret void
}

define internal void @tz.release() {
entry:
  %old = atomicrmw sub ptr @tz.users, i64 1 acq_rel
  %last = icmp eq i64 %old, 1
  br i1 %last, label %bucket, label %done
bucket:
  %i = phi i64 [ 0, %entry ], [ %next, %advance ]
  %slot = getelementptr [256 x ptr], ptr @tz.buckets, i64 0, i64 %i
  %head = load ptr, ptr %slot, align 8
  store ptr null, ptr %slot, align 8
  br label %node
node:
  %p = phi ptr [ %head, %bucket ], [ %tail, %drop ]
  %empty = icmp eq ptr %p, null
  br i1 %empty, label %advance, label %drop
drop:
  %tail = load ptr, ptr %p, align 8
  %owner = insertvalue %buf zeroinitializer, ptr %p, 0
  call void @buf.drop(%buf %owner)
  br label %node
advance:
  %next = add i64 %i, 1
  %all = icmp eq i64 %next, 256
  br i1 %all, label %done, label %bucket
done:
  ret void
}

define internal i64 @gown.time.keepZone(%buf %owner, i64 %bucket) {
entry:
  %fresh = extractvalue %buf %owner, 0
  %size = extractvalue %buf %owner, 1
  %room = icmp uge i64 %size, 32
  %inrange = icmp ult i64 %bucket, 256
  %ok = and i1 %room, %inrange
  call void @buf.check(i1 %ok)
  %n = sub i64 %size, 24
  %slot = getelementptr [256 x ptr], ptr @tz.buckets, i64 0, i64 %bucket
  %idptr = getelementptr %tz.node, ptr %fresh, i32 0, i32 1
  %lenptr = getelementptr %tz.node, ptr %fresh, i32 0, i32 2
  %data = getelementptr i8, ptr %fresh, i64 24
  store i64 %n, ptr %lenptr, align 8
  br label %retry
retry:
  %head = load atomic ptr, ptr %slot acquire, align 8
  br label %scan
scan:
  %p = phi ptr [ %head, %retry ], [ %older, %next ]
  %empty = icmp eq ptr %p, null
  br i1 %empty, label %choose, label %check
check:
  %previousLen = getelementptr %tz.node, ptr %p, i32 0, i32 2
  %len = load i64, ptr %previousLen, align 8
  %right = icmp eq i64 %len, %n
  br i1 %right, label %compare, label %next
compare:
  %i = phi i64 [ 0, %check ], [ %j, %step ]
  %a = getelementptr i8, ptr %data, i64 %i
  %index = add i64 %i, 24
  %b = getelementptr i8, ptr %p, i64 %index
  %x = load i8, ptr %a
  %y = load i8, ptr %b
  %same = icmp eq i8 %x, %y
  br i1 %same, label %step, label %next
step:
  %j = add i64 %i, 1
  %done = icmp eq i64 %j, %n
  br i1 %done, label %reuse, label %compare
reuse:
  %prior = getelementptr %tz.node, ptr %p, i32 0, i32 1
  %existing = load i64, ptr %prior, align 8
  call void @buf.drop(%buf %owner)
  ret i64 %existing
next:
  %older = load ptr, ptr %p, align 8
  br label %scan
choose:
  %first = icmp eq ptr %head, null
  br i1 %first, label %create, label %priorID
priorID:
  %link = getelementptr %tz.node, ptr %head, i32 0, i32 1
  %base = load i64, ptr %link, align 8
  %prev = lshr i64 %base, 32
  br label %create
create:
  %baseID = phi i64 [ %bucket, %choose ], [ %prev, %priorID ]
  %id = add i64 %baseID, 256
  %fits = icmp ult i64 %id, 2147483648
  br i1 %fits, label %publish, label %full
full:
  call void @buf.drop(%buf %owner)
  ret i64 0
publish:
  %key = shl i64 %id, 32
  store i64 %key, ptr %idptr, align 8
  store ptr %head, ptr %fresh, align 8
  %result = cmpxchg ptr %slot, ptr %head, ptr %fresh acq_rel acquire
  %won = extractvalue { ptr, i1 } %result, 1
  br i1 %won, label %success, label %retry
success:
  ret i64 %key
}

define internal i64 @tz.read(i64 %address) {
entry:
  %id = and i64 %address, -4294967296
  %offset = and i64 %address, 4294967295
  %upper = lshr i64 %id, 32
  %bucket = and i64 %upper, 255
  %slot = getelementptr [256 x ptr], ptr @tz.buckets, i64 0, i64 %bucket
  %head = load atomic ptr, ptr %slot acquire, align 8
  br label %scan
scan:
  %p = phi ptr [ %head, %entry ], [ %older, %next ]
  %live = icmp ne ptr %p, null
  call void @buf.check(i1 %live)
  %idptr = getelementptr %tz.node, ptr %p, i32 0, i32 1
  %current = load i64, ptr %idptr, align 8
  %matches = icmp eq i64 %id, %current
  br i1 %matches, label %read, label %next
next:
  %older = load ptr, ptr %p, align 8
  br label %scan
read:
  %length = getelementptr %tz.node, ptr %p, i32 0, i32 2
  %n = load i64, ptr %length, align 8
  %ok = icmp ult i64 %offset, %n
  call void @buf.check(i1 %ok)
  %at = add i64 %offset, 24
  %byte = getelementptr i8, ptr %p, i64 %at
  %v = load i8, ptr %byte
  %out = zext i8 %v to i64
  ret i64 %out
}
