.section .text.boot, "ax"
.global _start
_start:
    adr x0, message
    mov x1, #message_end - message
    mov x8, #0
    svc #0
    cmp x0, #message_end - message
    cset w0, ne
    mov x8, #1
    svc #0
    brk #0

message:
    .ascii "Hello from user space.\r\n"
message_end:
