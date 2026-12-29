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
