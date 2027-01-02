; The public settings follow the private bufio.Reader, then the raw byte
; offset, physical line number and a buffer of (line, byte column) pairs.
%csv.reader = type { %bufio.reader, i64, i64, i64, i64, i64, i64, i64, %buf }

define internal %csv.reader @gown.csv.NewReader(ptr %src) {
  %r = call %bufio.reader @gown.bufio.NewReader(ptr %src)
  %init = insertvalue %csv.reader zeroinitializer, %bufio.reader %r, 0
  %reader = insertvalue %csv.reader %init, i64 44, 1
  ret %csv.reader %reader
}

define internal { %buf, %error } @gown.csv.Reader.Read(ptr %owner) {
  %cp = getelementptr %csv.reader, ptr %owner, i32 0, i32 1
  %commentPtr = getelementptr %csv.reader, ptr %owner, i32 0, i32 2
  %fields = getelementptr %csv.reader, ptr %owner, i32 0, i32 3
  %lp = getelementptr %csv.reader, ptr %owner, i32 0, i32 4
  %tp = getelementptr %csv.reader, ptr %owner, i32 0, i32 5
  %offset = getelementptr %csv.reader, ptr %owner, i32 0, i32 6
  %line = getelementptr %csv.reader, ptr %owner, i32 0, i32 7
  %positions = getelementptr %csv.reader, ptr %owner, i32 0, i32 8
  %comma = load i64, ptr %cp, align 8
  %comment = load i64, ptr %commentPtr, align 8
  %lazy = load i64, ptr %lp, align 8
  %trim = load i64, ptr %tp, align 8
  %result = call { %buf, %buf, i64, %error } @gown.csv.readRecord(ptr %owner, i64 %comma, i64 %comment, ptr %fields, i64 %lazy, i64 %trim, ptr %offset, ptr %line)
  %row = extractvalue { %buf, %buf, i64, %error } %result, 0
  %next = extractvalue { %buf, %buf, i64, %error } %result, 1
  %changed = extractvalue { %buf, %buf, i64, %error } %result, 2
  %err = extractvalue { %buf, %buf, i64, %error } %result, 3
  %replace = icmp ne i64 %changed, 0
  br i1 %replace, label %update, label %keep
update:
  %old = load %buf, ptr %positions, align 8
  call void @buf.drop(%buf %old)
  store %buf %next, ptr %positions, align 8
  br label %done
keep:
  call void @buf.drop(%buf %next)
  br label %done
done:
  %a = insertvalue { %buf, %error } zeroinitializer, %buf %row, 0
  %b = insertvalue { %buf, %error } %a, %error %err, 1
  ret { %buf, %error } %b
}

define internal i64 @gown.csv.Reader.InputOffset(ptr %owner) {
  %p = getelementptr %csv.reader, ptr %owner, i32 0, i32 6
  %offset = load i64, ptr %p, align 8
  ret i64 %offset
}

define internal { i64, i64 } @gown.csv.Reader.FieldPos(ptr %owner, i64 %index) {
  %positions = getelementptr %csv.reader, ptr %owner, i32 0, i32 8
  %data = load %buf, ptr %positions, align 8
  %length = extractvalue %buf %data, 1
  %count = lshr i64 %length, 1
  %valid = icmp ult i64 %index, %count
  br i1 %valid, label %lookup, label %invalid
invalid:
  call void @llvm.trap()
  unreachable
lookup:
  %i = shl i64 %index, 1
  %start = call ptr @buf.at(ptr %positions, i64 %i, i64 8)
  %pos = load { i64, i64 }, ptr %start, align 8
  ret { i64, i64 } %pos
}
