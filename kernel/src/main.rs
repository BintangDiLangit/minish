#![no_std]
#![no_main]

mod fdt;
mod shell;
mod user;

use core::arch::global_asm;
use core::panic::PanicInfo;
use core::ptr::{read_volatile, write_volatile};
use core::slice;

global_asm!(
    ".section .text.boot, \"ax\"",
    ".global _start",
    "_start:",
    "msr daifset, #0xf",
    "ldr x0, =__stack_top",
    "mov sp, x0",
    "bl kernel_main",
);

unsafe extern "C" {
    static __dtb_start: u8;
    static __dtb_limit: u8;
}

#[unsafe(no_mangle)]
extern "C" fn kernel_main() -> ! {
    let start = &raw const __dtb_start;
    let limit = &raw const __dtb_limit;
    // SAFETY: The pinned QEMU machine owns and initializes this reserved RAM.
    let reserved = unsafe { slice::from_raw_parts(start, limit.addr() - start.addr()) };
    let Some(uart) = fdt::pl011_base(reserved) else {
        halt()
    };
    serial_write(uart, b"minish-os: booted\r\n");
    let minish_present = user::minish_present_at_reset();
    user::enable(uart);
    if minish_present {
        user::run_minish(uart);
        serial_write(uart, b"User-space Minish stopped.\r\n");
        halt()
    }
    shell::run(
        |bytes| serial_write(uart, bytes),
        || serial_read(uart),
        || user::run_hello(uart),
    )
}

fn serial_write(uart: usize, bytes: &[u8]) {
    // shortcut: use QEMU's emulated UART settings, initialize the clock and line for hardware.
    let flags = core::ptr::without_provenance::<u32>(uart + 0x18);
    let data = core::ptr::without_provenance_mut::<u32>(uart);
    for &byte in bytes {
        // SAFETY: The device tree identifies these aligned PL011 registers.
        unsafe {
            while read_volatile(flags) & (1 << 5) != 0 {
                core::hint::spin_loop();
            }
            write_volatile(data, u32::from(byte));
        }
    }
}

fn serial_read(uart: usize) -> u8 {
    let flags = core::ptr::without_provenance::<u32>(uart + 0x18);
    let data = core::ptr::without_provenance::<u32>(uart);
    // SAFETY: The device tree identifies these aligned PL011 registers.
    unsafe {
        while read_volatile(flags) & (1 << 4) != 0 {
            core::hint::spin_loop();
        }
        read_volatile(data) as u8
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    halt()
}

fn halt() -> ! {
    loop {
        // SAFETY: WFE leaves registers and memory unchanged.
        unsafe { core::arch::asm!("wfe", options(nomem, nostack, preserves_flags)) };
    }
}
