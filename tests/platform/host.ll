; Handwritten LLVM IR. The C caller owns the pair and the callback.
%Pair = type { i64, i64 }

define i64 @update(ptr %pair, ptr %callback) {
entry:
  %second = getelementptr %Pair, ptr %pair, i32 0, i32 1
  %a = load i64, ptr %pair, align 8
  %b = load i64, ptr %second, align 8
  %sum = add i64 %a, %b
  %result = call i64 %callback(i64 %sum)
  store i64 %result, ptr %second, align 8
  ret i64 %result
}
