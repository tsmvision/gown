; Native conversion primitives for validated decimal text. Keep the borrowed
; view bounded and always release the temporary terminator with its owner.
declare float @strtof(ptr, ptr)
declare double @strtod(ptr, ptr)
declare i32 @snprintf(ptr, i64, ptr, ...)
declare ptr @strchr(ptr, i32)
declare i32 @atoi(ptr)
@.decimal.e = private constant [5 x i8] c"%.*e\00"
@.decimal.f = private constant [5 x i8] c"%.*f\00"
@.decimal.g = private constant [5 x i8] c"%.*g\00"

define internal i64 @gown.internal.readDecimal(ptr %s, i64 %bits) {
entry:
  %input = load %buf, ptr %s, align 8
  %data = extractvalue %buf %input, 0
  %len = extractvalue %buf %input, 1
  %cap = add i64 %len, 1
  %copy = call %buf @buf.make(i64 %len, i64 %cap, i64 1)
  %dest = extractvalue %buf %copy, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %dest, ptr %data, i64 %len, i1 false)
  %small = icmp eq i64 %bits, 32
  br i1 %small, label %single, label %wide
single:
  %f = call float @strtof(ptr %dest, ptr null)
  %asdouble = fpext float %f to double
  br label %finish
wide:
  %d = call double @strtod(ptr %dest, ptr null)
  br label %finish
finish:
  %v = phi double [ %asdouble, %single ], [ %d, %wide ]
  call void @buf.drop(%buf %copy)
  %raw = bitcast double %v to i64
  ret i64 %raw
}

; For a finite number try each significand length up to the round-trip
; limit. The selected exponent is the one after decimal rounding.
define internal { i64, i64 } @gown.internal.shortestDecimal(i64 %raw, i64 %bits) {
entry:
  %bufptr = alloca [48 x i8], align 8
  %v = bitcast i64 %raw to double
  %small = icmp eq i64 %bits, 32
  %last = select i1 %small, i32 8, i32 16
  br label %loop
loop:
  %prec = phi i32 [ 0, %entry ], [ %next, %again ]
  %n = call i32 (ptr, i64, ptr, ...) @snprintf(ptr %bufptr, i64 48, ptr @.decimal.e, i32 %prec, double %v)
  %fits = icmp ult i32 %n, 48
  call void @buf.check(i1 %fits)
  br i1 %small, label %single, label %wide
single:
  %f = call float @strtof(ptr %bufptr, ptr null)
  %asdouble = fpext float %f to double
  br label %check
wide:
  %d = call double @strtod(ptr %bufptr, ptr null)
  br label %check
check:
  %parsed = phi double [ %asdouble, %single ], [ %d, %wide ]
  %equal = fcmp oeq double %parsed, %v
  br i1 %equal, label %found, label %again
again:
  %more = icmp ult i32 %prec, %last
  call void @buf.check(i1 %more)
  %next = add i32 %prec, 1
  br label %loop
found:
  %ep = call ptr @strchr(ptr %bufptr, i32 101)
  %valid = icmp ne ptr %ep, null
  call void @buf.check(i1 %valid)
  %start = getelementptr i8, ptr %ep, i64 1
  %e = call i32 @atoi(ptr %start)
  %exp = sext i32 %e to i64
  %width = zext i32 %prec to i64
  %digits = add i64 %width, 1
  %a = insertvalue { i64, i64 } zeroinitializer, i64 %digits, 0
  %out = insertvalue { i64, i64 } %a, i64 %exp, 1
  ret { i64, i64 } %out
}

; Space for the sign, 309 integer digits, the point, up to 340
; fractional places and the terminator at the maximum fixed precision.
define internal %buf @gown.internal.printDecimal(i64 %raw, i64 %fmt, i64 %precision) {
entry:
  %v = bitcast i64 %raw to double
  %prec = trunc i64 %precision to i32
  %ok = icmp ule i64 %precision, 340
  call void @buf.check(i1 %ok)
  %e = icmp eq i64 %fmt, 101
  %f = icmp eq i64 %fmt, 102
  %other = select i1 %f, ptr @.decimal.f, ptr @.decimal.g
  %format = select i1 %e, ptr @.decimal.e, ptr %other
  %storage = alloca [672 x i8], align 8
  %n = call i32 (ptr, i64, ptr, ...) @snprintf(ptr %storage, i64 672, ptr %format, i32 %prec, double %v)
  %fits = icmp ult i32 %n, 672
  call void @buf.check(i1 %fits)
  ; Some host libraries pad a small exponent to three digits.
  ; Match fmtEFG's two-digit minimum without touching e+100 or e-308.
  %len = zext i32 %n to i64
  %long = icmp uge i64 %len, 5
  br i1 %long, label %exponent, label %copy
exponent:
  %off = sub i64 %len, 5
  %tail = getelementptr i8, ptr %storage, i64 %off
  %letter = load i8, ptr %tail, align 1
  %marker = icmp eq i8 %letter, 101
  %first = getelementptr i8, ptr %tail, i64 2
  %leading = load i8, ptr %first, align 1
  %zero = icmp eq i8 %leading, 48
  %shorten = and i1 %marker, %zero
  br i1 %shorten, label %compact, label %copy
compact:
  %second = getelementptr i8, ptr %tail, i64 3
  %third = getelementptr i8, ptr %tail, i64 4
  %tens = load i8, ptr %second, align 1
  %ones = load i8, ptr %third, align 1
  store i8 %tens, ptr %first, align 1
  store i8 %ones, ptr %second, align 1
  %adjusted = sub i64 %len, 1
  br label %copy
copy:
  %size = phi i64 [ %len, %entry ], [ %len, %exponent ], [ %adjusted, %compact ]
  %owner = call %buf @buf.make(i64 %size, i64 %size, i64 1)
  %dest = extractvalue %buf %owner, 0
  call void @llvm.memcpy.p0.p0.i64(ptr %dest, ptr %storage, i64 %size, i1 false)
  ret %buf %owner
}
