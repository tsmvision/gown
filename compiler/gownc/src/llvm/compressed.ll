; All fallible DEFLATE constructors return owned state and a separate
; status. The only live loan points at the borrowed endpoint.
define internal { %compressed.stream, %error } @compressed.wrap(ptr %endpoint, { %buf, %buf, %error } %init) {
  %state = extractvalue { %buf, %buf, %error } %init, 0
  %data = extractvalue { %buf, %buf, %error } %init, 1
  %status = extractvalue { %buf, %buf, %error } %init, 2
  %a = insertvalue %compressed.stream zeroinitializer, ptr %endpoint, 0
  %b = insertvalue %compressed.stream %a, %buf %state, 1
  %c = insertvalue %compressed.stream %b, %buf %data, 2
  %stream = insertvalue %compressed.stream %c, %error %status, 3
  %pair = insertvalue { %compressed.stream, %error } zeroinitializer, %compressed.stream %stream, 0
  %result = insertvalue { %compressed.stream, %error } %pair, %error %status, 1
  ret { %compressed.stream, %error } %result
}
