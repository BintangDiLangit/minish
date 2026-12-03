#![no_std]
#![no_main]

#[path = "src/shell.rs"]
mod shell;

core::arch::global_asm!(
    r#"
    .section .text.boot, "ax"
    .ascii "MINISH01"
    .balign 16
    .global _start
_start:
    bl minish_main
    "#
);

#[unsafe(no_mangle)]
extern "C" fn minish_main() -> ! {
    shell::run(
        |bytes| {
            syscall::<0>(bytes.as_ptr().addr(), bytes.len());
        },
        || syscall::<2>(0, 0) as u8,
        || syscall::<3>(0, 0) as u32,
    )
}

fn syscall<const NUMBER: usize>(arg0: usize, arg1: usize) -> usize {
    let result;
    // SAFETY: The guest ABI takes x8/x0/x1 and returns x0. The vector
    // preserves the stack and the AArch64 C ABI's callee-saved registers.
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") arg0 => result,
            in("x1") arg1,
            in("x8") NUMBER,
            clobber_abi("C"),
        );
    }
    result
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
