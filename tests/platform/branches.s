.syntax unified
.cpu cortex-m4
.thumb

.text
.global branch_probe
.type branch_probe,%function
.thumb_func
branch_probe:
    cbz r0, .Lnear
    bkpt #0
    .space 10
.Lnear:
    bkpt #1
    cbnz r1, .Lfar
    bkpt #0
    .space 68
.Lfar:
    bkpt #2
.size branch_probe, .-branch_probe

@ The assembler selects Thumb modified immediates from the values below.
.global immediate_probe
.type immediate_probe,%function
.thumb_func
immediate_probe:
    movs.w r0, #0x80000000
    movs.w r1, #0x40000000
    movs.w r2, #0xa500
    movs.w r3, #0x1fe
    mov.w r12, #0x80000000
    movs.w r4, #0xff00ff00
    bkpt #3
.size immediate_probe, .-immediate_probe

@ Every BFI takes the low bits of its source, regardless of position.
.global insert_probe
.type insert_probe,%function
.thumb_func
insert_probe:
    bfi r12, r1, #1, #1
    bfi r4, r3, #9, #5
    bfi r5, r2, #31, #1
    bfi r6, r6, #16, #16
    bkpt #4
.size insert_probe, .-insert_probe
