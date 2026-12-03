from contextlib import contextmanager
import os
import select
import subprocess
import sys
import time


BOOT_MARKER = b"minish-os: booted"


@contextmanager
def qemu_guest(elf, *qemu_options, stdin=subprocess.DEVNULL):
    command = [
        "qemu-system-aarch64",
        "-machine", "virt-7.2,accel=tcg",
        "-cpu", "cortex-a57",
        "-smp", "1",
        "-m", "128M",
        "-display", "none",
        "-monitor", "none",
        "-serial", "stdio",
        "-net", "none",
        "-device", f"loader,file={elf},cpu-num=0",
        *qemu_options,
    ]
    with subprocess.Popen(command, stdin=stdin, stdout=subprocess.PIPE) as qemu:
        try:
            yield qemu
        finally:
            if qemu.poll() is None:
                qemu.terminate()
                try:
                    qemu.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    qemu.kill()
                    qemu.wait()


def saw_boot_marker(elf, timeout, *qemu_options):
    with qemu_guest(elf, *qemu_options) as qemu:
        deadline = time.monotonic() + timeout
        pending = b""
        while (remaining := deadline - time.monotonic()) > 0:
            ready, _, _ = select.select([qemu.stdout], [], [], remaining)
            if not ready:
                break
            chunk = os.read(qemu.stdout.fileno(), 4096)
            if not chunk:
                raise RuntimeError("QEMU closed serial output before the boot marker.")
            *lines, pending = (pending + chunk).split(b"\n")
            if any(line in (BOOT_MARKER, BOOT_MARKER + b"\r") for line in lines):
                print(BOOT_MARKER.decode())
                return True
            pending = pending[-(len(BOOT_MARKER) + 2):]
        return False


def expect_prompt(qemu, expected):
    deadline = time.monotonic() + 5
    output = b""
    while len(output) < len(expected) and (remaining := deadline - time.monotonic()) > 0:
        if not select.select([qemu.stdout], [], [], remaining)[0]:
            break
        chunk = os.read(qemu.stdout.fileno(), 4096)
        if not chunk:
            break
        output += chunk
    if output != expected:
        raise SystemExit(f"Expected serial output {expected!r}, got {output!r}.")
    print(output.decode(), end="", flush=True)


def check_user_program(kernel, hello, minish=None):
    loaders = ["-device", f"loader,file={hello}"]
    boot = BOOT_MARKER + b"\r\n"
    if minish is not None:
        loaders.extend(["-device", f"loader,file={minish}"])
        boot += b"Minish console syscall from EL0.\r\n"
    with qemu_guest(kernel, *loaders, stdin=subprocess.PIPE) as qemu:
        expect_prompt(qemu, boot + b"minish> ")
        for command, result in (
            (b"hello", b"Hello from user space."),
            (b"why", b'Program "hello" exited with code 0.'),
            (b"missing", b"Unknown command."),
            (b"why", b"The command was not found."),
            (b"hello", b"Hello from user space."),
            (b"why", b'Program "hello" exited with code 0.'),
        ):
            qemu.stdin.write(command + b"\r")
            qemu.stdin.flush()
            expect_prompt(qemu, command + b"\r\n" + result + b"\r\nminish> ")
        print()


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3, 4):
        raise SystemExit("Usage: python3 smoke.py KERNEL.ELF [HELLO.ELF [MINISH.ELF]]")
    elf = sys.argv[1]
    if len(sys.argv) == 4:
        check_user_program(elf, sys.argv[2], sys.argv[3])
        print("Minish EL0 shell and child process check passed.")
    elif len(sys.argv) == 3:
        check_user_program(elf, sys.argv[2])
        print("User-space smoke check passed.")
    else:
        if not saw_boot_marker(elf, 10):
            raise SystemExit("Kernel boot timed out before the serial marker.")
        if saw_boot_marker(elf, 1, "-S"):
            raise SystemExit("Paused QEMU unexpectedly emitted the boot marker.")
        print("Boot smoke check passed. The paused guest timed out as expected.")
