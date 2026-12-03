ENTRY(_start)

PHDRS { code PT_LOAD FLAGS(5); }

SECTIONS {
    . = 0x41400000;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) } :code
    .rodata : { *(.rodata .rodata.*) *(.got .got.*) } :code
    ASSERT(_start == 0x41400010, "unexpected Minish entry point")
    ASSERT(. <= 0x41600000, "Minish exceeds its 2 MiB mapping")
    /DISCARD/ : { *(.eh_frame .eh_frame_hdr) }
}
