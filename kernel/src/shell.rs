use core::fmt::{self, Write};

struct Console<W>(W);

impl<W: FnMut(&[u8])> Write for Console<W> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        (self.0)(text.as_bytes());
        Ok(())
    }
}

enum Report {
    Hello(u32),
    Unknown,
}

pub fn run(
    mut write_bytes: impl FnMut(&[u8]),
    mut read_byte: impl FnMut() -> u8,
    mut launch_hello: impl FnMut() -> u32,
) -> ! {
    let mut last = None;
    let mut line = [0; 64];
    loop {
        write_bytes(b"minish> ");
        let mut length = 0;
        let mut overflow = false;
        loop {
            let byte = read_byte();
            if matches!(byte, b'\r' | b'\n') {
                break;
            }
            if length < line.len() {
                line[length] = byte;
                length += 1;
            } else {
                overflow = true;
            }
            if byte.is_ascii_graphic() || byte == b' ' {
                write_bytes(&[byte]);
            }
        }
        write_bytes(b"\r\n");
        match (!overflow).then(|| line[..length].trim_ascii()) {
            Some(b"") => {}
            Some(b"hello") => last = Some(Report::Hello(launch_hello())),
            Some(b"why") => match last {
                Some(Report::Hello(256)) => {
                    write_bytes(b"Program \"hello\" stopped on a user-mode exception.\r\n")
                }
                Some(Report::Hello(status)) => {
                    let _ = write!(
                        Console(&mut write_bytes),
                        "Program \"hello\" exited with code {status}.\r\n"
                    );
                }
                Some(Report::Unknown) => write_bytes(b"The command was not found.\r\n"),
                None => write_bytes(b"Run a command, then type why.\r\n"),
            },
            _ => {
                last = Some(Report::Unknown);
                write_bytes(b"Unknown command.\r\n");
            }
        }
    }
}
