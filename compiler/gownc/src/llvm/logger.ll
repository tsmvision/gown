; A logger owns the prefix in field zero. Its non-escaping writer is the
; original checked interface descriptor, which remains live through use.
%logger = type { %buf, ptr, i64 }

define internal %logger @gown.log.New(ptr %w, %buf %prefix, i64 %flags) {
  %a = insertvalue %logger zeroinitializer, %buf %prefix, 0
  %b = insertvalue %logger %a, ptr %w, 1
  %c = insertvalue %logger %b, i64 %flags, 2
  ret %logger %c
}

define internal %buf @gown.log.Logger.Prefix(ptr %l) {
  %prefix = call %buf @gown.log.copyPrefix(ptr %l)
  ret %buf %prefix
}

define internal void @gown.log.Logger.SetPrefix(ptr %l, %buf %prefix) {
  %prev = load %buf, ptr %l, align 8
  call void @buf.drop(%buf %prev)
  store %buf %prefix, ptr %l, align 8
  ret void
}

define internal i64 @gown.log.Logger.Flags(ptr %l) {
  %addr = getelementptr %logger, ptr %l, i32 0, i32 2
  %flags = load i64, ptr %addr, align 8
  ret i64 %flags
}

define internal void @gown.log.Logger.SetFlags(ptr %l, i64 %flags) {
  %addr = getelementptr %logger, ptr %l, i32 0, i32 2
  store i64 %flags, ptr %addr, align 8
  ret void
}

define internal %error @gown.log.Logger.Output(ptr %l, i64 %depth, ptr %text) {
  %addr = getelementptr %logger, ptr %l, i32 0, i32 1
  %w = load ptr, ptr %addr, align 8
  %flags = call i64 @gown.log.Logger.Flags(ptr %l)
  %err = call %error @gown.log.output(ptr %w, ptr %l, i64 %flags, i64 %depth, ptr %text)
  ret %error %err
}

define internal void @gown.log.Logger.Printf(ptr %l, ptr %format, %buf %args) {
  %addr = getelementptr %logger, ptr %l, i32 0, i32 1
  %w = load ptr, ptr %addr, align 8
  %flags = call i64 @gown.log.Logger.Flags(ptr %l)
  call void @gown.log.formatOutput(ptr %w, ptr %l, i64 %flags, ptr %format, %buf %args)
  ret void
}
