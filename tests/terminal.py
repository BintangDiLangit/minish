import errno
import os
import pty
import select
import signal
import subprocess
import sys
import time


TIMEOUT = 5
PROMPT = b"minish> "


def read_prompt(terminal):
    deadline = time.monotonic() + TIMEOUT
    output = b""
    while not output.endswith(PROMPT):
        remaining = max(0, deadline - time.monotonic())
        if not select.select([terminal], [], [], remaining)[0]:
            raise AssertionError(f"Timed out waiting for the Minish prompt: {output!r}")
        try:
            chunk = os.read(terminal, 4096)
        except OSError as error:
            if error.errno != errno.EIO:
                raise
            chunk = b""
        if not chunk:
            raise AssertionError(f"Minish exited before returning to its prompt: {output!r}")
        output += chunk
    return output


def interrupt(pid, terminal, command, stages):
    os.write(terminal, command + b"\n")
    deadline = time.monotonic() + TIMEOUT
    while (remaining := deadline - time.monotonic()) > 0:
        processes = subprocess.check_output(
            ["ps", "-axo", "ppid=,comm="], text=True, timeout=remaining
        )
        children = [
            os.path.basename(program)
            for parent, program in (row.split(None, 1) for row in processes.splitlines())
            if parent == str(pid)
        ]
        if children.count("sleep") == stages:
            break
        time.sleep(0.02)
    else:
        raise AssertionError(f"Expected {stages} running stages for {command!r}")

    os.write(terminal, b"\x03")
    read_prompt(terminal)
    os.write(terminal, b"why\n")
    return read_prompt(terminal)


def check_terminal(binary):
    pid, terminal = pty.fork()
    if pid == 0:
        os.execl(binary, "minish")

    try:
        read_prompt(terminal)
        report = interrupt(pid, terminal, b"sleep 30", 1)
        assert b'Program "sleep" was interrupted by SIGINT.' in report, report
        report = interrupt(pid, terminal, b"sleep 30 | sleep 30 | sleep 30", 3)
        for stage in range(1, 4):
            expected = f'Stage {stage} program "sleep" was interrupted by SIGINT.'
            assert expected.encode() in report, report

        os.write(terminal, b"echo still here\n")
        assert b"\r\nstill here\r\n" in read_prompt(terminal)
        os.write(terminal, b"\x04")

        deadline = time.monotonic() + TIMEOUT
        while time.monotonic() < deadline:
            child, status = os.waitpid(pid, os.WNOHANG)
            if child:
                pid = None
                assert os.waitstatus_to_exitcode(status) == 0
                return
            time.sleep(0.02)
        raise AssertionError("Ctrl-D did not exit Minish.")
    finally:
        if pid is not None:
            try:
                os.killpg(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        os.close(terminal)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 tests/terminal.py PATH_TO_MINISH")
    check_terminal(os.path.abspath(sys.argv[1]))
    print("Ctrl-C, why, and prompt recovery passed for standalone and piped commands.")
