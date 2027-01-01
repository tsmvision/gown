; Copyright 2009 The Go Authors. All rights reserved.
; Use of this source code is governed by a BSD-style
; license that can be found in the LICENSE file.
;
; Adapted from go1.0.1 src/pkg/bytes/buffer.go.
; See upstream/go1.0.1/LICENSE and PATENTS.
; The receiver owns the storage. Only its read-only view can escape a call.
; Raw storage, first unread byte and the last read (-1 byte, 0 none,
; positive rune width). Only the raw descriptor reaches buf.drop.
%bytes.buffer = type { %buf, i64, i64 }

define internal %bytes.buffer @gown.bytes.NewBuffer(%buf %owned) {
  %b = insertvalue %bytes.buffer zeroinitializer, %buf %owned, 0
  ret %bytes.buffer %b
}

define internal %bytes.buffer @gown.bytes.NewBufferString(ptr %text) {
  %source = load %buf, ptr %text, align 8
  %p = extractvalue %buf %source, 0
  %n = extractvalue %buf %source, 1
  %bufval = call %buf @buf.make(i64 %n, i64 %n, i64 1)
  %dest = extractvalue %buf %bufval, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %dest, ptr %p, i64 %n, i1 false)
  %result = call %bytes.buffer @gown.bytes.NewBuffer(%buf %bufval)
  ret %bytes.buffer %result
}

define internal %buf @gown.bytes.Buffer.Bytes(ptr %owner) {
  %raw = load %bytes.buffer, ptr %owner, align 8
  %offset = extractvalue %bytes.buffer %raw, 1
  %data = extractvalue %bytes.buffer %raw, 0, 0
  %end = extractvalue %bytes.buffer %raw, 0, 1
  %limit = extractvalue %bytes.buffer %raw, 0, 2
  %start = getelementptr i8, ptr %data, i64 %offset
  %len = sub i64 %end, %offset
  %cap = sub i64 %limit, %offset
  %a = insertvalue %buf zeroinitializer, ptr %start, 0
  %b = insertvalue %buf %a, i64 %len, 1
  %view = insertvalue %buf %b, i64 %cap, 2
  ret %buf %view
}

define internal i64 @gown.bytes.Buffer.Len(ptr %owner) {
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %len = extractvalue %buf %view, 1
  ret i64 %len
}

define internal void @bytes.seek(ptr %owner, i64 %pos, i64 %read) {
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %last = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 2
  store i64 %pos, ptr %off, align 8
  store i64 %read, ptr %last, align 8
  ret void
}

define internal void @gown.bytes.Buffer.Truncate(ptr %owner, i64 %n) {
  %size = call i64 @gown.bytes.Buffer.Len(ptr %owner)
  %ok = icmp ule i64 %n, %size
  call void @buf.check(i1 %ok)
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %old = load i64, ptr %off, align 8
  %empty = icmp eq i64 %n, 0
  %pos = select i1 %empty, i64 0, i64 %old
  call void @bytes.seek(ptr %owner, i64 %pos, i64 0)
  %len = getelementptr %buf, ptr %owner, i32 0, i32 1
  %end = add i64 %pos, %n
  store i64 %end, ptr %len, align 8
  ret void
}

define internal void @gown.bytes.Buffer.Reset(ptr %owner) {
  call void @gown.bytes.Buffer.Truncate(ptr %owner, i64 0)
  ret void
}

; Recover space after a complete read. A growing buffer copies only unread
; bytes. The previous allocation is released through its original base.
define internal ptr @bytes.grow(ptr %owner, i64 %n) {
entry:
  %old = load %buf, ptr %owner, align 8
  %data = extractvalue %buf %old, 0
  %cap = extractvalue %buf %old, 2
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %from = extractvalue %buf %view, 0
  %len = extractvalue %buf %view, 1
  %empty = icmp eq i64 %len, 0
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %pos = load i64, ptr %off, align 8
  %offset = select i1 %empty, i64 0, i64 %pos
  %size = add i64 %len, %n
  %end = add i64 %offset, %size
  %fits = icmp ule i64 %end, %cap
  br i1 %fits, label %reuse, label %allocate
allocate:
  %twice = mul i64 %cap, 2
  %target = add i64 %twice, %n
  %zero = icmp eq i64 %cap, 0
  %short = icmp ule i64 %n, 64
  %small = and i1 %zero, %short
  %newcap = select i1 %small, i64 64, i64 %target
  %new = call %buf @buf.make(i64 %size, i64 %newcap, i64 1)
  %dest = extractvalue %buf %new, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %dest, ptr %from, i64 %len, i1 false)
  call void @buf.drop(%buf %old)
  store %buf %new, ptr %owner, align 8
  call void @bytes.seek(ptr %owner, i64 0, i64 0)
  %tail = getelementptr i8, ptr %dest, i64 %len
  ret ptr %tail
reuse:
  call void @bytes.seek(ptr %owner, i64 %offset, i64 0)
  %changed = insertvalue %buf %old, i64 %end, 1
  store %buf %changed, ptr %owner, align 8
  %index = add i64 %offset, %len
  %start = getelementptr i8, ptr %data, i64 %index
  ret ptr %start
}

define internal { i64, %error } @gown.bytes.Buffer.Write(ptr %owner, ptr %src) {
  %source = load %buf, ptr %src, align 8
  %data = extractvalue %buf %source, 0
  %n = extractvalue %buf %source, 1
  %start = call ptr @bytes.grow(ptr %owner, i64 %n)
  call void @llvm.memcpy.p0.p0.i64(ptr %start, ptr %data, i64 %n, i1 false)
  %result = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  ret { i64, %error } %result
}

define internal { i64, %error } @gown.bytes.Buffer.WriteString(ptr %owner, ptr %src) {
  %result = call { i64, %error } @gown.bytes.Buffer.Write(ptr %owner, ptr %src)
  ret { i64, %error } %result
}

define internal %error @gown.bytes.Buffer.WriteByte(ptr %owner, i64 %value) {
  %p = call ptr @bytes.grow(ptr %owner, i64 1)
  call void @buf.byte(ptr %p, i64 %value)
  ret %error zeroinitializer
}

define internal %buf @gown.bytes.Buffer.Next(ptr %owner, i64 %n) {
  %valid = icmp sge i64 %n, 0
  call void @buf.check(i1 %valid)
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %available = extractvalue %buf %view, 1
  %short = icmp ult i64 %available, %n
  %take = select i1 %short, i64 %available, i64 %n
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %old = load i64, ptr %off, align 8
  %pos = add i64 %old, %take
  %ok = icmp ne i64 %take, 0
  %last = select i1 %ok, i64 -1, i64 0
  call void @bytes.seek(ptr %owner, i64 %pos, i64 %last)
  %prefix = insertvalue %buf %view, i64 %take, 1
  ret %buf %prefix
}

define internal { i64, %error } @gown.bytes.Buffer.Read(ptr %owner, ptr %dst) {
entry:
  %bufval = load %buf, ptr %dst, align 8
  %limit = extractvalue %buf %bufval, 1
  %len = call i64 @gown.bytes.Buffer.Len(ptr %owner)
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %end, label %read
end:
  call void @gown.bytes.Buffer.Reset(ptr %owner)
  %nonzero = icmp ne i64 %limit, 0
  %cause = select i1 %nonzero, ptr @.eof, ptr null
  %result = insertvalue { i64, %error } zeroinitializer, ptr %cause, 1, 0
  ret { i64, %error } %result
read:
  %prefix = call %buf @gown.bytes.Buffer.Next(ptr %owner, i64 %limit)
  %data = extractvalue %buf %prefix, 0
  %n = extractvalue %buf %prefix, 1
  %to = extractvalue %buf %bufval, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %data, i64 %n, i1 false)
  %success = insertvalue { i64, %error } zeroinitializer, i64 %n, 0
  ret { i64, %error } %success
}

define internal { i64, %error } @gown.bytes.Buffer.ReadByte(ptr %owner) {
entry:
  %prefix = call %buf @gown.bytes.Buffer.Next(ptr %owner, i64 1)
  %n = extractvalue %buf %prefix, 1
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %end, label %read
end:
  call void @gown.bytes.Buffer.Reset(ptr %owner)
  ret { i64, %error } { i64 0, %error { ptr @.eof, ptr null, i64 0 } }
read:
  %p = extractvalue %buf %prefix, 0
  %b = load i8, ptr %p, align 1
  %v = zext i8 %b to i64
  %result = insertvalue { i64, %error } zeroinitializer, i64 %v, 0
  ret { i64, %error } %result
}

define internal %error @gown.bytes.Buffer.UnreadByte(ptr %owner) {
entry:
  %raw = load %bytes.buffer, ptr %owner, align 8
  %last = extractvalue %bytes.buffer %raw, 2
  %ok = icmp ne i64 %last, 0
  br i1 %ok, label %undo, label %fail
undo:
  %off = extractvalue %bytes.buffer %raw, 1
  %pos = sub i64 %off, 1
  call void @bytes.seek(ptr %owner, i64 %pos, i64 0)
  ret %error zeroinitializer
fail:
  %err = call %error @gown.bytes.invalidUnreadByte()
  ret %error %err
}

define internal { i64, %error } @gown.bytes.Buffer.WriteRune(ptr %owner, i64 %r) {
  %scratch = alloca [4 x i8], align 1
  %descriptor = alloca %buf, align 8
  %temp = insertvalue %buf { ptr null, i64 4, i64 4 }, ptr %scratch, 0
  store %buf %temp, ptr %descriptor, align 8
  %n = call i64 @gown.bytes.encodeBuffered(ptr %descriptor, i64 %r)
  %prefix = insertvalue %buf %temp, i64 %n, 1
  store %buf %prefix, ptr %descriptor, align 8
  %result = call { i64, %error } @gown.bytes.Buffer.Write(ptr %owner, ptr %descriptor)
  ret { i64, %error } %result
}

define internal { i64, i64, %error } @gown.bytes.Buffer.ReadRune(ptr %owner) {
entry:
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %len = extractvalue %buf %view, 1
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %end, label %read
end:
  call void @gown.bytes.Buffer.Reset(ptr %owner)
  ret { i64, i64, %error } { i64 0, i64 0, %error { ptr @.eof, ptr null, i64 0 } }
read:
  %input = alloca %buf, align 8
  store %buf %view, ptr %input, align 8
  %pair = call { i64, i64 } @gown.bytes.decodeBuffered(ptr %input)
  %r = extractvalue { i64, i64 } %pair, 0
  %width = extractvalue { i64, i64 } %pair, 1
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %from = load i64, ptr %off, align 8
  %to = add i64 %from, %width
  call void @bytes.seek(ptr %owner, i64 %to, i64 %width)
  %a = insertvalue { i64, i64, %error } zeroinitializer, i64 %r, 0
  %result = insertvalue { i64, i64, %error } %a, i64 %width, 1
  ret { i64, i64, %error } %result
}

define internal %error @gown.bytes.Buffer.UnreadRune(ptr %owner) {
entry:
  %raw = load %bytes.buffer, ptr %owner, align 8
  %last = extractvalue %bytes.buffer %raw, 2
  %ok = icmp sgt i64 %last, 0
  br i1 %ok, label %undo, label %fail
undo:
  %off = extractvalue %bytes.buffer %raw, 1
  %storage = extractvalue %bytes.buffer %raw, 0
  %prefix = insertvalue %buf %storage, i64 %off, 1
  %input = alloca %buf, align 8
  store %buf %prefix, ptr %input, align 8
  %pair = call { i64, i64 } @gown.bytes.decodeLastBuffered(ptr %input)
  %width = extractvalue { i64, i64 } %pair, 1
  %pos = sub i64 %off, %width
  call void @bytes.seek(ptr %owner, i64 %pos, i64 0)
  ret %error zeroinitializer
fail:
  %err = call %error @gown.bytes.invalidUnreadRune()
  ret %error %err
}

define internal { %buf, %error } @gown.bytes.Buffer.ReadBytes(ptr %owner, i64 %delim) {
  %valid = icmp ult i64 %delim, 256
  call void @buf.check(i1 %valid)
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %input = alloca %buf, align 8
  store %buf %view, ptr %input, align 8
  %line = call { %buf, %error } @gown.bytes.readUntil(ptr %input, i64 %delim)
  %n = extractvalue { %buf, %error } %line, 0, 1
  ; Keep the historical ReadBytes behavior for the last-read flag.
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %old = load i64, ptr %off, align 8
  %pos = add i64 %old, %n
  store i64 %pos, ptr %off, align 8
  ret { %buf, %error } %line
}

define internal { %buf, %error } @gown.bytes.Buffer.ReadString(ptr %owner, i64 %delim) {
  %line = call { %buf, %error } @gown.bytes.Buffer.ReadBytes(ptr %owner, i64 %delim)
  %data = extractvalue { %buf, %error } %line, 0
  %readErr = extractvalue { %buf, %error } %line, 1
  %input = alloca %buf, align 8
  store %buf %data, ptr %input, align 8
  %result = call { %buf, %error } @gown.bytes.bufferText(ptr %input)
  call void @buf.drop(%buf %data)
  %issue = extractvalue { %buf, %error } %result, 1, 0
  %ok = icmp eq ptr %issue, null
  %text = insertvalue { %buf, %error } %result, %error %readErr, 1
  %out = select i1 %ok, { %buf, %error } %text, { %buf, %error } %result
  ret { %buf, %error } %out
}

define internal %buf @gown.bytes.Buffer.String(ptr %owner) {
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %input = alloca %buf, align 8
  store %buf %view, ptr %input, align 8
  %result = call { %buf, %error } @gown.bytes.bufferText(ptr %input)
  %cause = extractvalue { %buf, %error } %result, 1, 0
  %valid = icmp eq ptr %cause, null
  call void @buf.check(i1 %valid)
  %text = extractvalue { %buf, %error } %result, 0
  ret %buf %text
}

; ReadFrom offers all spare capacity, with at least MinRead bytes per call.
; Reclaim the consumed prefix before growing when that suffices.
define internal void @bytes.tail(ptr %owner, ptr %window) {
entry:
  %min = call i64 @gown.bytes.minRead()
  %raw = load %bytes.buffer, ptr %owner, align 8
  %base = extractvalue %bytes.buffer %raw, 0, 0
  %end = extractvalue %bytes.buffer %raw, 0, 1
  %cap = extractvalue %bytes.buffer %raw, 0, 2
  %off = extractvalue %bytes.buffer %raw, 1
  %free = sub i64 %cap, %end
  %need = icmp ult i64 %free, %min
  %total = add i64 %free, %off
  %fits = icmp uge i64 %total, %min
  %shift = and i1 %need, %fits
  br i1 %shift, label %compact, label %reserve
compact:
  %len = sub i64 %end, %off
  %from = getelementptr i8, ptr %base, i64 %off
  call void @llvm.memmove.p0.p0.i64(ptr %base, ptr %from, i64 %len, i1 false)
  %packed = insertvalue %bytes.buffer %raw, i64 %len, 0, 1
  %moved = insertvalue %bytes.buffer %packed, i64 0, 1
  store %bytes.buffer %moved, ptr %owner, align 8
  br label %reserve
reserve:
  %start = call ptr @bytes.grow(ptr %owner, i64 %min)
  %larger = load %buf, ptr %owner, align 8
  %newcap = extractvalue %buf %larger, 2
  %reserved = extractvalue %buf %larger, 1
  %used = sub i64 %reserved, %min
  %size = getelementptr %buf, ptr %owner, i32 0, i32 1
  store i64 %used, ptr %size, align 8
  %room = sub i64 %newcap, %used
  %a = insertvalue %buf zeroinitializer, ptr %start, 0
  %b = insertvalue %buf %a, i64 %room, 1
  %slice = insertvalue %buf %b, i64 %room, 2
  store %buf %slice, ptr %window, align 8
  ret void
}

define internal { i64, %error } @gown.bytes.Buffer.ReadFrom(ptr %owner, ptr %reader) {
entry:
  %window = alloca %buf, align 8
  %size = getelementptr %buf, ptr %owner, i32 0, i32 1
  br label %read
read:
  %total = phi i64 [ 0, %entry ], [ %count, %check ]
  %stalls = phi i64 [ 0, %entry ], [ %next, %check ]
  call void @bytes.tail(ptr %owner, ptr %window)
  %result = call { i64, %error, i64 } @gown.bytes.readChunk(ptr %reader, ptr %window)
  %n = extractvalue { i64, %error, i64 } %result, 0
  %err = extractvalue { i64, %error, i64 } %result, 1
  %stop = extractvalue { i64, %error, i64 } %result, 2
  %old = load i64, ptr %size, align 8
  %new = add i64 %old, %n
  store i64 %new, ptr %size, align 8
  %count = add i64 %total, %n
  %done = icmp ne i64 %stop, 0
  br i1 %done, label %finish, label %check
check:
  %empty = icmp eq i64 %n, 0
  %inc = add i64 %stalls, 1
  %next = select i1 %empty, i64 %inc, i64 0
  %limit = icmp eq i64 %next, 100
  br i1 %limit, label %idle, label %read
idle:
  %problem = call %error @gown.bytes.stalledReader()
  br label %finish
finish:
  %status = phi %error [ %err, %read ], [ %problem, %idle ]
  %pair = insertvalue { i64, %error } zeroinitializer, i64 %count, 0
  %out = insertvalue { i64, %error } %pair, %error %status, 1
  ret { i64, %error } %out
}

define internal { i64, %error } @gown.bytes.Buffer.WriteTo(ptr %owner, ptr %writer) {
entry:
  %view = call %buf @gown.bytes.Buffer.Bytes(ptr %owner)
  %data = alloca %buf, align 8
  store %buf %view, ptr %data, align 8
  %result = call { i64, %error } @gown.bytes.writeOnce(ptr %writer, ptr %data)
  %cause = extractvalue { i64, %error } %result, 1, 0
  %ok = icmp eq ptr %cause, null
  br i1 %ok, label %drained, label %failed
drained:
  call void @gown.bytes.Buffer.Reset(ptr %owner)
  ret { i64, %error } %result
failed:
  %n = extractvalue { i64, %error } %result, 0
  %off = getelementptr %bytes.buffer, ptr %owner, i32 0, i32 1
  %old = load i64, ptr %off, align 8
  %pos = add i64 %old, %n
  call void @bytes.seek(ptr %owner, i64 %pos, i64 0)
  ret { i64, %error } %result
}

; io.Copy evaluates its destination first, including the WriterTo fast path.
define internal { i64, %error } @gown.bytes.copyViaWriteTo(ptr %dst, ptr %src) {
  %result = call { i64, %error } @gown.bytes.Buffer.WriteTo(ptr %src, ptr %dst)
  ret { i64, %error } %result
}
