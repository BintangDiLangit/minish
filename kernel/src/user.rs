use core::arch::{asm, global_asm};
use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicBool, Ordering};

const BLOCK: usize = 2 * 1024 * 1024;
const HELLO_IMAGE: usize = 0x4100_0000;
const MINISH_IMAGE: usize = 0x4140_0000;
const MINISH_ENTRY: usize = MINISH_IMAGE + 16;
const RAM_BASE: usize = 0x4000_0000;
const NORMAL_BLOCK: u64 = (1 << 10) | (3 << 8) | 1;
const USER_READ_ONLY: u64 = 3 << 6;
const USER_READ_WRITE: u64 = 1 << 6;
const PXN: u64 = 1 << 53;
const UXN: u64 = 1 << 54;

#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut ROOT: Table = Table([0; 512]);
static mut DEVICES: Table = Table([0; 512]);
static mut RAM: Table = Table([0; 512]);
static MINISH_EL0_REPORTED: AtomicBool = AtomicBool::new(false);

global_asm!(include_str!("user_entry.S"));

unsafe extern "C" {
    static user_vectors: u8;
    fn enter_user(entry: usize, stack_top: usize, uart: usize) -> u32;
}

pub fn enable(uart: usize) {
    const ACCESSED_BLOCK: u64 = (1 << 10) | 1;
    const DEVICE: u64 = 1 << 2;
    const KERNEL: usize = 0x4020_0000;

    // The pinned virt machine places its UART in the low 1 GiB.
    assert!(uart < 1 << 30);
    let root = addr_of_mut!(ROOT).cast::<u64>();
    let devices = addr_of_mut!(DEVICES).cast::<u64>();
    let ram = addr_of_mut!(RAM).cast::<u64>();
    // SAFETY: Boot is single-core and these aligned tables are exclusively
    // initialized here before being handed to the EL1 translation hardware.
    unsafe {
        root.write(devices.addr() as u64 | 3);
        root.add(1).write(ram.addr() as u64 | 3);
        let uart_block = uart / BLOCK;
        devices
            .add(uart_block)
            .write((uart_block * BLOCK) as u64 | ACCESSED_BLOCK | DEVICE | PXN | UXN);
        ram.add((KERNEL - RAM_BASE) / BLOCK)
            .write(KERNEL as u64 | NORMAL_BLOCK | UXN);

        // 39-bit TTBR0, 4 KiB tables, inner-shareable WBWA walks, no TTBR1 walks.
        let tcr = 25u64 | (1 << 23) | (3 << 12) | (1 << 10) | (1 << 8);
        // MAIR index 0 is normal WBWA memory. Index 1 is device nGnRE.
        asm!(
            "dsb sy",
            "msr mair_el1, {mair}",
            "msr tcr_el1, {tcr}",
            "msr ttbr0_el1, {root}",
            "msr vbar_el1, {vectors}",
            "isb",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            "mrs {control}, sctlr_el1",
            "orr {control}, {control}, #1",
            "msr sctlr_el1, {control}",
            "isb",
            mair = in(reg) 0x04ffu64,
            tcr = in(reg) tcr,
            root = in(reg) root,
            vectors = in(reg) &raw const user_vectors,
            control = out(reg) _,
        );
    }
}

pub fn run_hello(uart: usize) -> u32 {
    run_image(HELLO_IMAGE, HELLO_IMAGE, uart)
}

pub fn minish_present_at_reset() -> bool {
    // SAFETY: Before enabling the MMU this is readable guest RAM reserved
    // for the optional ELF loaded by QEMU.
    let header = unsafe { core::ptr::with_exposed_provenance::<[u8; 8]>(MINISH_IMAGE).read() };
    &header == b"MINISH01"
}

pub fn run_minish(uart: usize) -> u32 {
    run_image(MINISH_IMAGE, MINISH_ENTRY, uart)
}

fn run_image(base: usize, entry: usize, uart: usize) -> u32 {
    set_mapping(base, true);
    // SAFETY: QEMU preloaded the trusted image at its fixed entry point.
    let status = unsafe { enter_user(entry, base + 2 * BLOCK, uart) };
    set_mapping(base, false);
    status
}

fn set_mapping(base: usize, enable: bool) {
    let ram = addr_of_mut!(RAM).cast::<u64>();
    let (text, stack) = if enable {
        (
            base as u64 | NORMAL_BLOCK | USER_READ_ONLY | PXN,
            (base + BLOCK) as u64 | NORMAL_BLOCK | USER_READ_WRITE | PXN | UXN,
        )
    } else {
        (0, 0)
    };
    // SAFETY: Base is the kernel-selected address of one of the two images.
    // Only the boot CPU updates these slots, with interrupts masked.
    unsafe {
        let text_slot = ram.add((base - RAM_BASE) / BLOCK);
        text_slot.write_volatile(text);
        text_slot.add(1).write_volatile(stack);
    }
    sync_mappings();
}

fn sync_mappings() {
    // SAFETY: This runs at EL1 on the single boot CPU with interrupts masked.
    unsafe { asm!("dsb sy", "tlbi vmalle1", "dsb sy", "isb", options(nostack)) };
}

#[unsafe(no_mangle)]
extern "C" fn user_syscall(
    address: usize,
    count: usize,
    uart: usize,
    entry: usize,
    return_pc: usize,
    number: usize,
) -> usize {
    let from_minish =
        entry == MINISH_ENTRY && (MINISH_ENTRY + 4..MINISH_IMAGE + BLOCK).contains(&return_pc);
    match number {
        0 => {}
        2 if from_minish => return usize::from(super::serial_read(uart)),
        3 if from_minish => {
            // The EL1 vector has saved the suspended shell's return state.
            set_mapping(MINISH_IMAGE, false);
            let status = run_hello(uart);
            set_mapping(MINISH_IMAGE, true);
            return status as usize;
        }
        _ => return usize::MAX,
    }
    let base = entry & !(BLOCK - 1);
    let limit = base + 2 * BLOCK;
    // Only accept a bounded read from the isolated user image or stack.
    if count > 256 || address < base || address > limit || count > limit - address {
        return usize::MAX;
    }
    if from_minish && !MINISH_EL0_REPORTED.swap(true, Ordering::Relaxed) {
        super::serial_write(uart, b"Minish console syscall from EL0.\r\n");
    }
    // SAFETY: The validated range lies inside the two mapped user RAM blocks.
    let bytes =
        unsafe { core::slice::from_raw_parts(core::ptr::with_exposed_provenance(address), count) };
    super::serial_write(uart, bytes);
    count
}
