; An exclusive receiver and its checked Read method. Both live through this call.
%reader = type { ptr, ptr }
define internal { i64, %error } @gown.io.Reader.Read(ptr %reader_ptr, ptr %dst) {
  %pair = load %reader, ptr %reader_ptr, align 8
  %object = extractvalue %reader %pair, 0
  %method = extractvalue %reader %pair, 1
  %result = call { i64, %error } %method(ptr %object, ptr %dst)
  ret { i64, %error } %result
}
