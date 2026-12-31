; Native conversion primitives for validated decimal text. Keep the borrowed
; view bounded and always release the temporary terminator with its owner.
declare float @strtof(ptr, ptr)
declare double @strtod(ptr, ptr)
declare i32 @snprintf(ptr, i64, ptr, ...)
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

; A Gown number already travels as raw bits. Narrow before exposing
; binary32, including the sign bit on zero.
define internal i64 @gown.internal.decimalBits(i64 %raw, i64 %width) {
entry:
  %small = icmp eq i64 %width, 32
  br i1 %small, label %narrow, label %wide
narrow:
  %v = bitcast i64 %raw to double
  %f = fptrunc double %v to float
  %bits = bitcast float %f to i32
  %out = zext i32 %bits to i64
  ret i64 %out
wide:
  ret i64 %raw
}

; Same result order as bits.Mul64.
define internal { i64, i64 } @gown.internal.mul64(i64 %x, i64 %y) {
entry:
  %a = zext i64 %x to i128
  %b = zext i64 %y to i128
  %product = mul i128 %a, %b
  %shifted = lshr i128 %product, 64
  %high = trunc i128 %shifted to i64
  %low = trunc i128 %product to i64
  %pair = insertvalue { i64, i64 } zeroinitializer, i64 %high, 0
  %out = insertvalue { i64, i64 } %pair, i64 %low, 1
  ret { i64, i64 } %out
}

define internal { i64, i64 } @gown.internal.decimalPower(i64 %exp) {
entry:
  %index = add i64 %exp, 348
  %valid = icmp ult i64 %index, 696
  call void @buf.check(i1 %valid)
  %p = getelementptr [696 x { i64, i64 }], ptr @.decimal.powers, i64 0, i64 %index
  %pair = load { i64, i64 }, ptr %p, align 8
  ret { i64, i64 } %pair
}

; Private to the ASCII formatter. The argument is moved, never borrowed.
define internal %buf @gown.internal.finishDecimal(%buf %text) {
entry:
  ret %buf %text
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
