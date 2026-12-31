define internal { %buf, %error } @gown.os.ReadFile(ptr %path) {
entry:
  %pair = call { ptr, %error } @gown.os.Open(ptr %path)
  %file = extractvalue { ptr, %error } %pair, 0
  %failed = icmp eq ptr %file, null
  br i1 %failed, label %open_error, label %read
open_error:
  %reason = extractvalue { ptr, %error } %pair, 1
  %failure = insertvalue { %buf, %error } zeroinitializer, %error %reason, 1
  ret { %buf, %error } %failure

read:
  %data = phi %buf [ zeroinitializer, %entry ], [ %grown, %append ]
  %c = call i32 @fgetc(ptr %file)
  %eof = icmp slt i32 %c, 0
  br i1 %eof, label %close, label %append
append:
  %byte = zext i32 %c to i64
  %grown = call %buf @buf.append(%buf %data, i64 %byte, i64 1)
  br label %read
close:
  %status = call i32 @ferror(ptr %file)
  %closed = call i32 @fclose(ptr %file)
  %both = or i32 %status, %closed
  %ok = icmp eq i32 %both, 0
  br i1 %ok, label %success, label %discard
discard:
  call void @buf.drop(%buf %data)
  ret { %buf, %error } { %buf zeroinitializer, %error { ptr @.read_error, ptr null, i64 0 } }
success:
  %result = insertvalue { %buf, %error } zeroinitializer, %buf %data, 0
  ret { %buf, %error } %result
}
