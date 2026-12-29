; std host only. The backend resolves the target's errno accessor.
@.rb = private constant [3 x i8] c"rb\00"
@.read_error = private constant [17 x i8] c"file read failed\00"
declare ptr @fopen(ptr, ptr)
declare i32 @fgetc(ptr)
declare i32 @ferror(ptr)
declare i32 @fclose(ptr)
declare ptr @HOST_ERRNO()

define internal { %buf, %error } @gown.os.ReadFile(ptr %path) {
entry:
  %name = call ptr @string.data(ptr %path)
  %file = call ptr @fopen(ptr %name, ptr @.rb)
  %failed = icmp eq ptr %file, null
  br i1 %failed, label %open_error, label %read
open_error:
  %ep = call ptr @HOST_ERRNO()
  %errno = load i32, ptr %ep, align 4
  %missing = icmp eq i32 %errno, 2
  %reason = select i1 %missing, ptr @.not_found, ptr @.read_error
  %failure = insertvalue { %buf, %error } zeroinitializer, ptr %reason, 1, 0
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
  ret { %buf, %error } { %buf zeroinitializer, %error { ptr @.read_error, ptr null } }
success:
  %result = insertvalue { %buf, %error } zeroinitializer, %buf %data, 0
  ret { %buf, %error } %result
}
