ENTRY(_start)

PHDRS { code PT_LOAD FLAGS(5); }

SECTIONS {
    . = 0x41000000;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) } :code
    ASSERT(_start == 0x41000000, "unexpected hello entry point")
    ASSERT(. <= 0x41200000, "hello exceeds its 2 MiB mapping")
}
