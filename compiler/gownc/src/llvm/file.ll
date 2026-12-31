; Host file owners are either inactive (null) or hold one open stream.
@.rb = private constant [3 x i8] c"rb\00"
@.read_error = private constant [17 x i8] c"file read failed\00"
@.close_error = private constant [18 x i8] c"file close failed\00"
declare ptr @fopen(ptr, ptr)
declare i32 @fgetc(ptr)
declare i32 @ferror(ptr)
declare i32 @fclose(ptr)
declare ptr @HOST_ERRNO()

define internal { ptr, %error } @file.open(ptr %path, ptr %mode, i32 %perm) {
entry:
  %s = load %buf, ptr %path, align 8
  %len = extractvalue %buf %s, 1
  %cap = extractvalue %buf %s, 2
  %base = call ptr @string.data(ptr %path)
  %empty = icmp eq i64 %len, 0
  %direct = select i1 %empty, ptr @.empty, ptr %base
  %terminated = icmp ugt i64 %cap, %len
  %ready = or i1 %empty, %terminated
  br i1 %ready, label %open, label %terminate
terminate:
  ; Only C requires a trailing zero. Never pass bytes past the view to fopen.
  %copy = call %buf @string.own(ptr %base, i64 %len)
  %cstr = extractvalue %buf %copy, 0
  br label %open
open:
  %temporary = phi %buf [ zeroinitializer, %entry ], [ %copy, %terminate ]
  %name = phi ptr [ %direct, %entry ], [ %cstr, %terminate ]
  %file = call ptr @file.stream(ptr %name, ptr %mode, i32 %perm)
  %failed = icmp eq ptr %file, null
  br i1 %failed, label %open_error, label %success
open_error:
  %ep = call ptr @HOST_ERRNO()
  %errno = load i32, ptr %ep, align 4
  call void @buf.drop(%buf %temporary)
  %missing = icmp eq i32 %errno, 2
  %reading = icmp eq ptr %mode, @.rb
  %kind = select i1 %reading, ptr @.read_error, ptr @.write_error
  %reason = select i1 %missing, ptr @.not_found, ptr %kind
  %failure = insertvalue { ptr, %error } zeroinitializer, ptr %reason, 1, 0
  ret { ptr, %error } %failure
success:
  call void @buf.drop(%buf %temporary)
  %result = insertvalue { ptr, %error } zeroinitializer, ptr %file, 0
  ret { ptr, %error } %result
}

define internal %error @gown.os.File.Close(ptr %file) {
entry:
  %inactive = icmp eq ptr %file, null
  br i1 %inactive, label %failed, label %close
close:
  %status = call i32 @fclose(ptr %file)
  %ok = icmp eq i32 %status, 0
  br i1 %ok, label %success, label %failed
failed:
  ret %error { ptr @.close_error, ptr null, i64 0 }
success:
  ret %error zeroinitializer
}

define internal { i64, %error } @gown.os.File.Read(ptr %owner, ptr %dst) {
entry:
  %file = load ptr, ptr %owner, align 8
  %inactive = icmp eq ptr %file, null
  br i1 %inactive, label %failed, label %start
failed:
  ret { i64, %error } { i64 0, %error { ptr @.read_error, ptr null, i64 0 } }
start:
  %bufval = load %buf, ptr %dst, align 8
  %data = extractvalue %buf %bufval, 0
  %len = extractvalue %buf %bufval, 1
  br label %test
test:
  %i = phi i64 [ 0, %start ], [ %next, %store ]
  %result = insertvalue { i64, %error } zeroinitializer, i64 %i, 0
  %full = icmp eq i64 %i, %len
  br i1 %full, label %done, label %read
read:
  %c = call i32 @fgetc(ptr %file)
  %end = icmp slt i32 %c, 0
  br i1 %end, label %stop, label %store
store:
  %p = getelementptr i8, ptr %data, i64 %i
  %byte = trunc i32 %c to i8
  store i8 %byte, ptr %p, align 1
  %next = add i64 %i, 1
  br label %test
stop:
  %status = call i32 @ferror(ptr %file)
  %ok = icmp eq i32 %status, 0
  %reason = select i1 %ok, ptr @.eof, ptr @.read_error
  %partial = insertvalue { i64, %error } %result, ptr %reason, 1, 0
  ret { i64, %error } %partial
done:
  ret { i64, %error } %result
}
