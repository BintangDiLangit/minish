# Minish

A small Rust shell for running external commands and connecting processes
with OS pipes.

Requires Rust 1.87 or newer. Tested on macOS and Linux.

```sh
cargo run
```

```text
minish> cd src
minish> pwd
/path/to/minish/src
minish> seq 1 3 | wc -l
       3
```

Press Ctrl-D on an empty line to exit. When commands arrive through redirected
stdin, Minish reserves that input for command lines and gives each standalone
command or pipeline producer empty stdin.

`cd <directory>` changes the working directory for subsequent commands. Use
`cd` on its own to go to `$HOME`. Run `cd` on a separate line before a pipeline.

Use single or double quotes to keep spaces and pipe characters in one argument.
For example, `cd "My Projects"` passes a single folder name, and
`echo 'hello | world'` prints the pipe character. Use unquoted pipes to connect two or more
commands. Quotes preserve text literally, with no escape or variable
expansion.
On macOS and Linux, Ctrl-C interrupts commands in the terminal's foreground
process group and returns to the Minish prompt. Type `why` to see which
programs exited after receiving SIGINT.

## Inspect the last command with `why`

Type `why` after any command to see what Minish observed. It reports directory
changes, program exit statuses, launch failures, and parse errors. Each command
attempt replaces the previous report. Blank input and repeating `why` keep it.
External program output and error messages still appear directly in the terminal.

```text
minish> echo "notes.txt" | wc -l
       1
minish> why
Pipeline with 2 stages.
Pipe 1 ("echo" to "wc").
Bytes written to the pipe: 10. Newlines written: 1.
wc -l counts newline characters in its input.
Stage 1 program "echo" exited with code 0.
Stage 2 program "wc" exited with code 0.
```

Here `echo` sends the filename as text. To count the lines in the file, run
`cat notes.txt | wc -l`.

For each connection, the counts show what Minish wrote to the destination pipe. The destination may
exit before reading all of it. To include the first 256 bytes per pipe as an escaped,
in-memory preview, start Minish with `MINISH_PIPE_PREVIEW=1 cargo run`.

### Find where a pipeline lost its output

This pipeline starts with two lines, keeps the one containing `fix`, and
counts the result.

```text
minish> printf 'fix\nfeat\n' | grep fix | wc -l
1
minish> why
Pipeline with 3 stages.
Pipe 1 ("printf" to "grep").
Bytes written to the pipe: 9. Newlines written: 2.
Pipe 2 ("grep" to "wc").
Bytes written to the pipe: 4. Newlines written: 1.
wc -l counts newline characters in its input.
Stage 1 program "printf" exited with code 0.
Stage 2 program "grep" exited with code 0.
Stage 3 program "wc" exited with code 0.
```

Change the search to `missing` and inspect the new report.

```text
minish> printf 'fix\nfeat\n' | grep missing | wc -l
0
minish> why
Pipeline with 3 stages.
Pipe 1 ("printf" to "grep").
Bytes written to the pipe: 9. Newlines written: 2.
Pipe 2 ("grep" to "wc").
Bytes written to the pipe: 0. Newlines written: 0.
wc -l counts newline characters in its input.
Stage 1 program "printf" exited with code 0.
Stage 2 program "grep" exited with code 1.
Stage 3 program "wc" exited with code 0.
```

Two lines were sent to `grep` in both runs. In the second run, `grep`
found no match and exited with code 1. Pipe 2 carried zero bytes, so
`wc -l` successfully counted zero lines. To see a match again, use
`grep fix` or `grep feat`.

Run the smoke tests with `cargo test`.

On macOS and Linux, run these commands to test Ctrl-C in an interactive
pseudo-terminal. The check requires Python 3.9 or newer and verifies a standalone
command, a three-stage pipeline, and the prompt that returns afterward.

```sh
cargo build --locked
python3 tests/terminal.py target/debug/minish
```

Licensed under the MIT License.

## Minish OS prototype

The AArch64 prototype boots in QEMU, runs Minish at EL0, and launches the
bundled `hello` program. The [roadmap](ROADMAP.md#verify-the-el0-minish-shell)
includes the toolchain, build, and serial smoke test.
