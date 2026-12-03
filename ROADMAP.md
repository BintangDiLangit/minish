# Minish and the Rust OS

Build a dependable general-purpose Rust OS with Minish as its first shell.
Minish already traces shell behavior on macOS and Linux. The OS will need its
own kernel and user-space interfaces to run that shell.

## Milestones

| Milestone | Acceptance |
| --- | --- |
| Dependable Minish | A new user follows the README, runs a pipeline, asks `why`, corrects a surprising result, and can interrupt a foreground command without losing the prompt. |
| First kernel boot | A separate AArch64 Rust kernel loads directly as an ELF on QEMU `virt`. A documented headless command captures `minish-os: booted` on the serial console before a timeout. |
| First user-space program | The Minish serial prompt launches a separate `hello` ELF at EL0. The program writes to the console, exits, and `why` reports code 0. |
| Minish in user space | QEMU proves that the separate Minish ELF runs at EL0, launches the separate `hello` ELF, and reports the kernel's exit code 0 through `why` after resuming its own context. |
| Persistent user workflow | A user creates and reads a file, reboots, and finds the file intact. A later milestone adds networking and a deliberately chosen set of hardware drivers. |
| General-purpose OS | A third party can install a documented release on supported hardware, use it for regular work, and apply and recover from an update. |

## Verified milestone: Minish in user space

The separate guest Minish ELF now owns the prompt, command dispatch, and
`why` report. The kernel provides serial I/O and suspends Minish while
the separate `hello` ELF runs. Only the active program's code and stack
are mapped into user space.

The milestone passes when a clean QEMU run supplies both forms of evidence:

- The kernel observes a syscall from lower AArch64 exception level with the
  saved instruction address in the mapped Minish executable. The smoke
  test checks that evidence so the old kernel-resident prompt cannot pass.
- Over serial, typing `hello` runs the distinct user executable and prints
  its greeting. Minish resumes, `why` reports exit code 0, and the prompt
  can run the same sequence again. Boot and command waits are bounded.

Both forms of evidence passed from a clean build. The passing result
triggers the hourly automation's pause.

## Ready queue

1. [x] **Pin and verify the kernel toolchain.** Identify exact Rust and QEMU
   versions for the approved AArch64 target, an available versioned `virt`
   machine, and an explicit 64-bit CPU. Use an isolated or containerized QEMU
   setup if the host binary is unavailable. Record the versions, setup steps,
   and commands to verify the Rust target and QEMU machine and CPU support.
   Dependency: access to Rust and an AArch64-capable QEMU installation.
2. [x] **Build the first freestanding kernel ELF.** Keep it separate from the
   host Minish binary. Add the entry point, linker layout that reserves the
   device tree, and serial output via the PL011 described by that tree. A
   clean build must produce an AArch64 ELF with an entry point in a loadable
   executable segment. Dependency: the pinned Rust target from task 1.
3. [x] **Boot and verify the kernel in QEMU.** Run the ELF with the pinned
   QEMU `virt` and CPU using the generic loader in headless mode. Add a
   documented smoke check that captures serial output, passes on
   `minish-os: booted`, and fails when the marker is absent at the timeout.
   Verify both paths and confirm the check shuts down QEMU after each run.
   Dependencies: the QEMU setup from task 1 and the kernel ELF from task 2.
4. [x] **Make foreground interrupt verification reproducible.** Add an
   automated pseudo-terminal test that starts the actual Minish binary,
   interrupts a standalone command and a three-stage pipeline, checks the
   `why` report, and runs a follow-up command at the returned prompt.
   Dependency: a built Minish binary and a host with pseudo-terminal support.
   Bound the test with a timeout and run it and the existing suite on macOS
   and Linux where available.
5. [x] **Document a complete pipeline debugging example.** Exercise both the
   successful and no-match cases of `printf 'fix\nfeat\n' | grep fix | wc -l`
   and show how `why` identifies the stage that produced no output.
   Dependency: the shipped v0.7 behavior and the sample commands on the host.
   Run both examples through the built binary and check the documented line
   counts and stage exit codes against the actual output.
6. [x] **Run the first user-space program.** Boot into the Minish serial
   prompt, run the bundled `hello` ELF at EL0, and check its output and
   exit code through `why`. Verify that an unknown command and a user fault
   return to the prompt. This milestone uses the approved AArch64 QEMU boot.
7. [x] **Prove the EL0 Minish entry path.** Start a separate guest Minish
   ELF with its own mapped code and stack and verify an EL0 console syscall
   in QEMU. Use the result to refine the next task for saving the shell
   context, running `hello`, and returning its exit code. Dependencies:
   the pinned toolchain and current EL0 `hello` demo.
8. [x] **Return a child exit status to EL0 Minish.** Have the shell
   request `hello` through a syscall. Save the shell context beyond the
   syscall, switch to the separate `hello` image and stack, and resume
   Minish with the child's observed exit status. The QEMU check must show
   the greeting followed by the resumed Minish prompt reporting code 0 on
   two launches. Dependency: the verified EL0 entry path in task 7.

## Research findings

### 2026-12-03

- **First kernel boot.** The development Mac reports `arm64`. Rust provides
  a tier-2 bare-metal AArch64 target with `core` and support for `alloc`.
  QEMU's Arm `virt` machine provides a PL011 serial device and requires an
  explicit 64-bit CPU choice. Its generic loader can load an ELF and set
  CPU 0 to its entry point. That makes a single-CPU AArch64 `virt` guest
  with a headless serial console the recommended first target. An x86-64
  guest also has a tier-2 Rust bare-metal target and remains an option if
  PC hardware is the first target.
  [Rust AArch64](https://doc.rust-lang.org/rustc/platform-support/aarch64-unknown-none.html) ·
  [QEMU Arm virt](https://www.qemu.org/docs/master/system/arm/virt.html) ·
  [QEMU generic loader](https://www.qemu.org/docs/master/system/generic-loader.html) ·
  [Rust x86-64](https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html)
- **Boot contract and acceptance.** For bare-metal `virt`, QEMU documents
  the device tree at the beginning of RAM. The Linux direct-boot protocol
  uses a register for that pointer. Reserve the device-tree region in the
  ELF memory layout and use the tree to locate the serial device. After
  approval, pin the Rust and QEMU versions and an explicit versioned machine
  and CPU. A clean build and one headless command must print the agreed
  serial marker before a bounded timeout. Missing output must fail the check.
  The ELF load layout, CPU entry state, and serial path still need a boot
  test. `qemu-system-aarch64` was absent from this session's PATH.
  [QEMU bare-metal hardware configuration](https://www.qemu.org/docs/master/system/arm/virt.html#hardware-configuration-information-for-bare-metal-programming) ·
  [Linux AArch64 boot contract](https://docs.kernel.org/arch/arm64/booting.html)
- **First user-space prompt.** At commit `d74fbe8`, Minish uses Rust
  `std` for terminal I/O, environment and working-directory access,
  process launch and wait, pipes, and relay threads. Unix interrupt handling
  uses `libc`. The lexer can be reused after separating token parsing from
  construction of `std::process::Command`. The first guest demo needs a
  console, a user-mode loader and launch path for one known program, a way to
  pass arguments and standard I/O handles, and exit and wait semantics. Boot
  to `minish>`, run that program, show its output, and ask `why` for its
  exit code. Pipe tracing adds bounded buffers, EOF and reader-close behavior,
  and concurrent progress. Working directories, environment, and terminal
  signals are later parity work. A guest runtime and syscall ABI remain open.
  [Minish source](src/main.rs) ·
  [Rust process builder](https://doc.rust-lang.org/std/process/struct.Command.html) ·
  [Rust pipe semantics](https://doc.rust-lang.org/std/io/fn.pipe.html)

## Decisions and blockers

- **Approved on 2026-12-03.** Use AArch64 on QEMU `virt` with direct ELF
  loading for the first emulator-only kernel milestone. The hourly
  implementation run can build and test this path locally.

## Kernel toolchain

Use Rust 1.87.0 with `aarch64-unknown-none-softfloat` and QEMU 7.2.22
(Debian package revision `1:7.2+dfsg-7+deb12u18+b3`). The first guest uses
`virt-7.2` with TCG, a `cortex-a57` CPU, one core, and 128 MiB of RAM.
The soft-float target lets the initial kernel use a calling convention that
does not rely on floating-point argument registers.
[Rust AArch64 target](https://doc.rust-lang.org/rustc/platform-support/aarch64-unknown-none.html) ·
[Debian QEMU package](https://packages.debian.org/bookworm/qemu-system-arm)

Build and verify the isolated toolchain from the repository root:

```sh
docker build --platform linux/arm64 --tag minish-kernel-toolchain:2026-12-03 kernel
docker run --rm --platform linux/arm64 --network none minish-kernel-toolchain:2026-12-03 sh -ec '
  rustc --version
  rustup target list --installed | grep -Fx aarch64-unknown-none-softfloat
  qemu-system-aarch64 --version
  qemu-system-aarch64 -machine help | grep "^virt-7[.]2 "
  qemu-system-aarch64 -cpu help | grep cortex-a57
'
```

The Dockerfile pins the Rust image digest and QEMU package version. A fresh
build requires that Debian still serve the pinned package.

## Build the kernel and user program

After building the pinned toolchain above, build the two ELFs from the repository root:

```sh
mkdir -p target
docker run --rm --platform linux/arm64 --network none \
  -v "$PWD/kernel:/kernel:ro" -v "$PWD/target:/out" \
  minish-kernel-toolchain:2026-12-03 sh /kernel/build.sh /out
```

The linker reserves the first 2 MiB of guest RAM for the device tree.
The kernel starts at `0x40200000`, reads the matching PL011 node from the
device tree, and uses the pinned QEMU emulation's serial settings.
[QEMU bare-metal memory layout](https://www.qemu.org/docs/master/system/arm/virt.html#hardware-configuration-information-for-bare-metal-programming) ·
[Devicetree binary format](https://devicetree-specification.readthedocs.io/en/stable/flattened-format.html) ·
[QEMU 7.2.22 PL011 implementation](https://github.com/qemu/qemu/blob/v7.2.22/hw/char/pl011.c)

## Verify the kernel boot

After building the ELF, run the headless smoke check from the repository root:

```sh
docker run --rm --platform linux/arm64 --network none \
  -v "$PWD/kernel:/kernel:ro" -v "$PWD/target:/out:ro" \
  minish-kernel-toolchain:2026-12-03 python3 /kernel/smoke.py /out/kernel.elf
```

The check requires the full `minish-os: booted` serial line within ten
seconds. It also runs a paused guest to confirm the missing-marker deadline.
The runner terminates and reaps QEMU after each attempt.

## Verify the first user-space program

```sh
docker run --rm --platform linux/arm64 --network none \
  -v "$PWD/kernel:/kernel:ro" -v "$PWD/target:/out:ro" \
  minish-kernel-toolchain:2026-12-03 python3 /kernel/smoke.py /out/kernel.elf /out/hello.elf
```

The test boots QEMU, sends `hello` and `why` over serial, checks the
greeting and exit code, then verifies recovery after an unknown command.
QEMU preloads the bundled `hello` ELF. The kernel launches it at EL0 with
a read-only program mapping and a writable, non-executable stack. The two
user calls are console write and process exit. This milestone uses a
kernel-resident Minish prompt and a single fixed user image.
[Arm exception model](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Exception%20model.pdf?revision=a62f2bf2-b08a-4a4f-8cbe-38c67ddf4434)

## Verify the EL0 Minish shell

The build also produces `target/minish.elf`. Load it to verify the separate
shell image and its child launch:

```sh
docker run --rm --platform linux/arm64 --network none \
  -v "$PWD/kernel:/kernel:ro" -v "$PWD/target:/out:ro" \
  minish-kernel-toolchain:2026-12-03 python3 /kernel/smoke.py \
  /out/kernel.elf /out/hello.elf /out/minish.elf
```

The kernel emits the EL0 evidence only when the saved return address lies
in the active Minish image. The test sends `hello` and `why` twice, checks
both greeting and status lines, and confirms recovery after an unknown
command. The guest currently launches the bundled `hello` image with a
synchronous syscall.

## Handoff

Weekly research updates this roadmap with dated findings, primary source links,
and small tasks with dependencies and acceptance checks. Hourly implementation
takes one ready task and appends the result and verification below. Both runs
preserve completed work and user decisions.

### Verified work

- Minish v0.7 supports multi-stage pipelines and reports counts per pipe and
  exit status per stage. The nine-test suite and interactive interruption
  checks passed on macOS and Linux.
- 2026-12-03. Built the pinned arm64 toolchain container, compiled a
  freestanding Rust probe, and verified its object header was AArch64.
  Started the pinned QEMU machine paused and shut it down cleanly over QMP.
  The machine check used no kernel image.
- 2026-12-03. Built the freestanding AArch64 ELF with the pinned container.
  Verified that all load segments fit in guest RAM and leave the device-tree
  region clear, and that the entry sits inside the executable segment. A
  one-off headless QEMU run printed `minish-os: booted` before timeout.
- 2026-12-03. Ran the repeatable smoke check against a clean ELF
  build. The normal guest emitted the marker and the paused guest timed
  out as expected. A temporary ELF with an altered marker produced exit
  status 1 at the deadline. No QEMU processes remained after either command.
- 2026-12-03. Added the documented `tests/terminal.py` check. It sends
  Ctrl-C to the running Minish binary through a pseudo-terminal, confirms
  SIGINT in `why` for a standalone command and all three pipeline stages,
  runs a follow-up command, and exits with Ctrl-D. The terminal check and
  all nine Rust tests passed on macOS and Linux using Rust 1.87.0.
- 2026-12-03. Documented the successful and no-match three-stage pipeline
  examples. Both README transcripts match the built Minish binary on macOS
  and Linux after trimming the leading padding in the numeric output.
  The focused pipeline integration test passed on both platforms.
- 2026-12-03. Booted QEMU into `minish>`, launched the separate `hello` ELF
  at EL0 twice, and verified the greeting and `why` exit code 0 on both
  launches. A temporary user ELF proved rejection of a syscall buffer
  pointing at kernel memory and recovery after a direct access fault.
  The boot-only QEMU check, host terminal check, and nine host Rust tests passed.
- 2026-12-03. QEMU ran the separate `minish.elf` at `0x41400010`.
  The probe used its own mapped stack, called the kernel from EL0, printed
  its message, and exited with code 0. A temporary image with an altered
  header returned to the old prompt and failed the EL0 smoke check. The
  kernel boot and original `hello` checks also passed.
- 2026-12-03. The clean three-image QEMU build verified an EL0 syscall
  from Minish, two independent launches of `hello`, and exit code 0 from
  `why` after each return. A temporary `hello` image that exited 7 made
  `why` report 7. The original QEMU checks, nine host Rust tests, and
  interactive host terminal test also passed.
