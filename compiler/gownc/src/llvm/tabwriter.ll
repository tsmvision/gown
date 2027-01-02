; An exclusive io.Writer loan, one owned byte buffer, five options and two
; parser fields. Each operation lends the embedded array to checked Gown.
%tabwriter.writer = type { %bytes.buffer, ptr, [7 x i64] }

define internal %tabwriter.writer @gown.tabwriter.NewWriter(ptr %target, i64 %min, i64 %tab, i64 %padding, i64 %padchar, i64 %flags) {
  %a = icmp ult i64 %min, 1152921504606846976
  %b = icmp ult i64 %tab, 1152921504606846976
  %c = icmp ult i64 %padding, 1152921504606846976
  %d = icmp ult i64 %padchar, 256
  %e = icmp sge i64 %flags, 0
  %ab = and i1 %a, %b
  %cd = and i1 %c, %d
  %abcd = and i1 %ab, %cd
  %ok = and i1 %abcd, %e
  call void @buf.check(i1 %ok)
  %s0 = insertvalue %tabwriter.writer zeroinitializer, ptr %target, 1
  %s1 = insertvalue %tabwriter.writer %s0, i64 %min, 2, 0
  %s2 = insertvalue %tabwriter.writer %s1, i64 %tab, 2, 1
  %s3 = insertvalue %tabwriter.writer %s2, i64 %padding, 2, 2
  %s4 = insertvalue %tabwriter.writer %s3, i64 %padchar, 2, 3
  %s5 = insertvalue %tabwriter.writer %s4, i64 %flags, 2, 4
  ret %tabwriter.writer %s5
}

define internal { i64, %error } @gown.tabwriter.Writer.Write(ptr %owner, ptr %src) {
  %sink = getelementptr %tabwriter.writer, ptr %owner, i32 0, i32 1
  %target = load ptr, ptr %sink
  %data = getelementptr %tabwriter.writer, ptr %owner, i32 0, i32 2
  %view = insertvalue %buf { ptr null, i64 7, i64 7 }, ptr %data, 0
  %cfg = alloca %buf
  store %buf %view, ptr %cfg
  %result = call { i64, %error } @gown.tabwriter.write(ptr %target, ptr %owner, ptr %cfg, ptr %src)
  ret { i64, %error } %result
}

define internal %error @gown.tabwriter.Writer.Flush(ptr %owner) {
  %sink = getelementptr %tabwriter.writer, ptr %owner, i32 0, i32 1
  %target = load ptr, ptr %sink
  %data = getelementptr %tabwriter.writer, ptr %owner, i32 0, i32 2
  %view = insertvalue %buf { ptr null, i64 7, i64 7 }, ptr %data, 0
  %cfg = alloca %buf
  store %buf %view, ptr %cfg
  %result = call %error @gown.tabwriter.flush(ptr %target, ptr %owner, ptr %cfg)
  ret %error %result
}
