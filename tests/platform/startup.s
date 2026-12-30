.syntax unified
.cpu cortex-m4
.thumb

.section .isr_vector,"a",%progbits
.word 0x20002000
.word Reset_Handler
.space 14 * 4
.word irq_adapter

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
    ldr r0, .Lram
    adds r0, #32
    ldr r1, .Lcallback
    bl update
    ldr r2, .Lram
    str r0, [r2, #48]
    str r1, [r2, #52]
    ldr r3, .Lram
    ldr r0, [r3, #64]
    ldr r1, .Lread
    ldr r2, .Lwrite
    adds r3, #68
    bl transfer
    ldr r1, .Lram
    str r0, [r1, #72]
    bkpt #0
    b .
.size Reset_Handler, .-Reset_Handler

.balign 4
.Lram:
    .word 0x20000000
.Lcallback:
    .word double_value
.Lread:
    .word read_word
.Lwrite:
    .word write_word

.type double_value,%function
.thumb_func
double_value:
    adds r0, r0, r0
    adcs r1, r1
    bx lr
.size double_value, .-double_value

@ Device access belongs to the emulator adapter. Gown receives only callbacks.
.type read_word,%function
.thumb_func
read_word:
    ldr r1, .Ldevice
    ldr r0, [r1, r0]
    bx lr
.size read_word, .-read_word

.type write_word,%function
.thumb_func
write_word:
    ldr r1, .Ldevice
    str r0, [r1, #8]
    ldr r0, [r1, #12]
    bx lr
.size write_word, .-write_word

.balign 4
.Ldevice:
    .word 0x40000000

@ The emulator returns here after the adapter restores its link register.
.type irq_return,%function
.thumb_func
irq_return:
    bkpt #3
.type irq_adapter,%function
.thumb_func
irq_adapter:
    push {r4, lr}
    ldr r1, .Lirq
    ldr r0, [r1, #12]
    adds r2, r1, #4
    bl record_irq
    pop {r4, pc}
.size irq_adapter, .-irq_adapter

.balign 4
.Lirq:
    .word 0x20000054

@ The event probe runs in a fresh memory bank, independently of reset.
@ The caller must preserve both remaining callbacks across the read.
.global probe_read
.type probe_read,%function
.thumb_func
probe_read:
    ldr r3, .Levent_ram
    ldr r0, [r3, #4]
    movs r1, #0
    movs r2, #0
    bx lr
.size probe_read, .-probe_read

.global probe_report
.type probe_report,%function
.thumb_func
probe_report:
    ldr r3, .Levent_ram
    str r0, [r3, #8]
    str r1, [r3, #12]
    str r2, [r3, #16]
    movs r2, #0
    bx lr
.size probe_report, .-probe_report

.global probe_done
.type probe_done,%function
.thumb_func
probe_done:
    bx lr
.size probe_done, .-probe_done

.balign 4
.Levent_ram:
    .word 0x20000000

@ Capture AAPCS arguments before touching the stack. The second input is
@ doubleword-aligned in r2:r3 and the fourth starts at sp + 8.
.global probe_combine
.type probe_combine,%function
.thumb_func
probe_combine:
    ldr r1, .Lpacket_ram
    str r0, [r1, #4]
    str r2, [r1, #8]
    str r3, [r1, #12]
    ldr r0, [sp]
    str r0, [r1, #16]
    ldr r0, [sp, #8]
    str r0, [r1, #24]
    ldr r0, [sp, #12]
    str r0, [r1, #28]
    ldr r0, [r1, #56]
    ldr r1, [r1, #60]
    bx lr
.size probe_combine, .-probe_combine

@ The third input begins at sp. Clobber both volatile result words so the
@ Gown caller has to preserve the previous callback's result.
.global probe_packet_report
.type probe_packet_report,%function
.thumb_func
probe_packet_report:
    ldr r3, .Lpacket_ram
    str r0, [r3, #32]
    str r1, [r3, #36]
    str r2, [r3, #40]
    ldr r0, [sp]
    str r0, [r3, #48]
    ldr r0, [sp, #4]
    str r0, [r3, #52]
    movs r0, #0
    movs r1, #0
    bx lr
.size probe_packet_report, .-probe_packet_report

@ The first two inputs use r0 and r2:r3. Each following unsigned word
@ starts a new 16-byte pair with an aligned signed doubleword at +8.
.global probe_wide
.type probe_wide,%function
.thumb_func
probe_wide:
    ldr r1, .Lpacket_ram
    str r0, [r1, #4]
    str r2, [r1, #8]
    str r3, [r1, #12]
    ldr r0, [sp]
    str r0, [r1, #16]
    ldr r0, [sp, #8]
    str r0, [r1, #24]
    ldr r0, [sp, #12]
    str r0, [r1, #28]
    ldr r0, [sp, #16]
    str r0, [r1, #32]
    ldr r0, [sp, #24]
    str r0, [r1, #40]
    ldr r0, [sp, #28]
    str r0, [r1, #44]
    ldr r0, [sp, #32]
    str r0, [r1, #48]
    ldr r0, [sp, #40]
    str r0, [r1, #56]
    ldr r0, [sp, #44]
    str r0, [r1, #60]
    ldr r0, [r1, #72]
    ldr r1, [r1, #76]
    bx lr
.size probe_wide, .-probe_wide

@ The emulator observes the live register and stack arguments on entry.
@ Return both words of a caller-selected result without touching the stack.
.global probe_tail
.type probe_tail,%function
.thumb_func
probe_tail:
    ldr r3, .Lpacket_ram
    ldr r0, [r3, #72]
    ldr r1, [r3, #76]
    bx lr
.size probe_tail, .-probe_tail

.balign 4
.Lpacket_ram:
    .word 0x20000000
