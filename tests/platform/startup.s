.syntax unified
.cpu cortex-m4
.thumb

.section .isr_vector,"a",%progbits
.word 0x20002000
.word Reset_Handler

.section .text.Reset_Handler,"ax",%progbits
.global Reset_Handler
.type Reset_Handler,%function
.thumb_func
Reset_Handler:
    ldr r2, .Lram
    ldr r0, [r2]
    ldr r1, [r2, #4]
    bl add_one
    ldr r2, .Lram
    str r0, [r2, #8]
    str r1, [r2, #12]
    ldr r0, .Lram
    adds r1, r0, #20
    bl increment_word
    bkpt #0
    b .
.size Reset_Handler, .-Reset_Handler

.balign 4
.Lram:
    .word 0x20000000
