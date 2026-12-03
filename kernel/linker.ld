ENTRY(_start)

PHDRS {
    code PT_LOAD FLAGS(5);
    data PT_LOAD FLAGS(6);
}

SECTIONS {
    /* QEMU puts the bare-metal device tree at the start of RAM. */
    __dtb_start = 0x40000000;
    . = __dtb_start + 2M;
    __dtb_limit = .;

    .text : {
        KEEP(*(.text.boot))
        *(.text .text.*)
    } :code
    .rodata : { *(.rodata .rodata.*) } :code

    . = ALIGN(4096);
    .data : { *(.data .data.*) *(.got .got.*) } :data
    .bss (NOLOAD) : {
        *(.bss .bss.*)
        . = ALIGN(16);
        . += 16K;
        __stack_top = .;
    } :data
    ASSERT(__stack_top <= 0x40400000, "kernel exceeds its 2 MiB mapping")

    /DISCARD/ : { *(.eh_frame .eh_frame_hdr) }
}
