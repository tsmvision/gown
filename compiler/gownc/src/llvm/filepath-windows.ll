; RtlIsDosDeviceName_U examines one NUL-terminated UTF-16 component.
; The caller owns the buffer until this read-only call returns.
declare i32 @RtlIsDosDeviceName_U(ptr)
; Debug information uses slots 0-4 and 10 onwards.
!llvm.linker.options = !{!5}
!5 = !{!"/DEFAULTLIB:ntdll.lib"}

define internal i64 @gown.internal.dosDevice(ptr %data) {
entry:
  %p = load ptr, ptr %data
  %result = call i32 @RtlIsDosDeviceName_U(ptr %p)
  %value = zext i32 %result to i64
  ret i64 %value
}
