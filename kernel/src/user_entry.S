.section .text.user, "ax"
.balign 2048
.global user_vectors
user_vectors:
.macro vector handler
    b \handler
    .space 124
.endm
.rept 8
    vector kernel_fault
.endr
    vector lower_sync
.rept 7
    vector kernel_fault
.endr

kernel_fault:
    wfe
    b kernel_fault

.global enter_user
enter_user:
    sub sp, sp, #128
    stp x19, x20, [sp, #0]
    stp x21, x22, [sp, #16]
    stp x23, x24, [sp, #32]
    stp x25, x26, [sp, #48]
    stp x27, x28, [sp, #64]
    stp x29, x30, [sp, #80]
    str x2, [sp, #96]
    str x0, [sp, #112]
    msr elr_el1, x0
    msr sp_el0, x1
    mov x3, #0x3c0
    msr spsr_el1, x3
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30
        mov x\n, xzr
    .endr
    eret

lower_sync:
    mrs x9, esr_el1
    lsr x10, x9, #26
    cmp x10, #0x15
    b.ne user_fault
    tst x9, #0xffff
    b.ne user_fault
    cmp x8, #1
    b.eq user_exit
    // The guest syscall ABI permits caller-saved register clobbers.
    ldr x2, [sp, #96]
    ldr x3, [sp, #112]
    mrs x4, elr_el1
    mov x5, x8
    // Launching hello can overwrite all three exception-return registers.
    mrs x9, spsr_el1
    mrs x10, sp_el0
    stp x4, x9, [sp, #-32]!
    stp x10, x30, [sp, #16]
    bl user_syscall
    ldp x10, x30, [sp, #16]
    ldp x4, x9, [sp], #32
    msr elr_el1, x4
    msr spsr_el1, x9
    msr sp_el0, x10
    eret

user_exit:
    and w0, w0, #0xff
    b restore_kernel
user_fault:
    mov w0, #256
restore_kernel:
    ldp x19, x20, [sp, #0]
    ldp x21, x22, [sp, #16]
    ldp x23, x24, [sp, #32]
    ldp x25, x26, [sp, #48]
    ldp x27, x28, [sp, #64]
    ldp x29, x30, [sp, #80]
    add sp, sp, #128
    ret
