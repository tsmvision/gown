; Only programs registering a file handler link the file adapter.
define internal void @gown.http.ServeMux.Handle(ptr %mux, ptr %pattern, ptr %prefix, ptr %root) {
  call void @http.pushPair(ptr %mux, ptr %pattern, ptr @http.fileHandler)
  call void @http.pushPair(ptr %mux, ptr %prefix, ptr %root)
  ret void
}

define internal void @http.fileHandler(ptr %writer, ptr %request) {
  %req = load %http.request, ptr %request, align 8
  %path = extractvalue %http.request %req, 3
  %prefix = extractvalue %http.request %req, 4
  %root = extractvalue %http.request %req, 5
  %result = call { i64, %buf, %buf } @gown.http.files.serveFile(ptr %path, ptr %prefix, ptr %root)
  %status = extractvalue { i64, %buf, %buf } %result, 0
  %kind = extractvalue { i64, %buf, %buf } %result, 1
  %body = extractvalue { i64, %buf, %buf } %result, 2
  ; The static file callback runs first on a blank writer. Hand it the
  ; checked Content-Type directly and copy the text through the normal writer.
  %header = getelementptr %http.writer, ptr %writer, i32 0, i32 1
  store %buf %kind, ptr %header, align 8
  call void @gown.http.ResponseWriter.WriteHeader(ptr %writer, i64 %status)
  %text = alloca %buf, align 8
  store %buf %body, ptr %text, align 8
  call { i64, %error } @gown.http.writeString(ptr %writer, ptr %text)
  call void @buf.drop(%buf %body)
  ret void
}
