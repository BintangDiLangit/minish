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

Run the smoke tests with `cargo test`.

Licensed under the MIT License.
