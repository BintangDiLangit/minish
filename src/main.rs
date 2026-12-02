use std::env;
use std::io::{self, IsTerminal, Read, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    #[cfg(unix)]
    if interactive {
        handle_terminal_interrupts()?;
    }
    let mut line = String::new();
    let mut trace = Vec::new();
    let capture_preview = env::var_os("MINISH_PIPE_PREVIEW").is_some_and(|value| value == "1");

    loop {
        if interactive {
            print!("minish> ");
            io::stdout().flush()?;
        }

        line.clear();
        if stdin.read_line(&mut line)? == 0 {
            if interactive {
                println!();
            }
            return Ok(());
        }

        if let Err(error) = run(&line, interactive, capture_preview, &mut trace) {
            let message = error.to_string();
            trace.push(format!("Error: {}", message.escape_debug()));
            eprintln!("minish: {}", message.escape_debug());
        }
    }
}

#[cfg(unix)]
fn handle_terminal_interrupts() -> io::Result<()> {
    extern "C" fn keep_shell_running(_: libc::c_int) {}

    // A caught signal resets to its default at exec. SIG_IGN would carry over.
    // SAFETY: The handler has the signal ABI and performs no work.
    let handler = keep_shell_running as *const () as libc::sighandler_t;
    let previous = unsafe { libc::signal(libc::SIGINT, handler) };
    if previous == libc::SIG_ERR {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn run(
    line: &str,
    interactive: bool,
    capture_preview: bool,
    trace: &mut Vec<String>,
) -> io::Result<()> {
    let mut commands = match parse(line) {
        Ok(commands) if commands.is_empty() => return Ok(()),
        Ok(commands) => commands,
        Err(error) => {
            trace.clear();
            trace.push("Minish could not parse the command. No programs started.".into());
            return Err(error);
        }
    };

    if matches!(commands.as_slice(), [command] if command.get_program() == "why" && command.get_args().len() == 0)
    {
        if trace.is_empty() {
            println!("Run a command, then type why.");
        }
        for observation in trace {
            println!("{observation}");
        }
        return Ok(());
    }
    trace.clear();

    if !interactive {
        commands[0].stdin(Stdio::null());
    }

    if let [left] = commands.as_mut_slice() {
        if left.get_program() == "cd" {
            let previous = env::current_dir();
            change_directory(left).inspect_err(|_| {
                trace.push("cd could not change the working directory.".into());
            })?;
            match (previous, env::current_dir()) {
                (Ok(from), Ok(to)) => {
                    trace.push(format!(
                        "cd changed the working directory from {from:?} to {to:?}."
                    ));
                }
                _ => trace.push("cd changed the working directory.".into()),
            }
            return Ok(());
        }
        if left.get_program() == "why" {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "usage: why"));
        }
        let label = format!("Program {:?}", left.get_program());
        let mut child = start(left, &label, trace)?;
        return wait(&mut child, &label, trace);
    }
    for built_in in ["cd", "why"] {
        if commands
            .iter()
            .any(|command| command.get_program() == built_in)
        {
            trace.push("Minish rejected the pipeline. No programs started.".into());
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{built_in} must run on its own"),
            ));
        }
    }

    run_pipeline(commands, capture_preview, trace)
}

#[derive(Default)]
struct PipeStats {
    bytes: u64,
    newlines: u64,
    preview: Vec<u8>,
}

fn run_pipeline(
    mut commands: Vec<Command>,
    capture_preview: bool,
    trace: &mut Vec<String>,
) -> io::Result<()> {
    let programs: Vec<_> = commands
        .iter()
        .map(|command| format!("{:?}", command.get_program()))
        .collect();
    let labels: Vec<_> = programs
        .iter()
        .enumerate()
        .map(|(index, program)| format!("Stage {} program {program}", index + 1))
        .collect();
    trace.push(format!("Pipeline with {} stages.", commands.len()));

    let mut pipes = Vec::new();
    for index in 0..commands.len() - 1 {
        let (source, writer) = io::pipe()?;
        let (reader, destination) = io::pipe()?;
        commands[index].stdout(writer);
        let next = &mut commands[index + 1];
        next.stdin(reader);
        let counts_lines = next.get_program() == "wc" && next.get_args().eq(["-l"]);
        pipes.push((source, destination, counts_lines));
    }

    let mut children = Vec::new();
    let mut failure = None;
    for (index, mut command) in commands.into_iter().enumerate() {
        match start(&mut command, &labels[index], trace) {
            Ok(child) => children.push(child),
            Err(error) => {
                for label in &labels[index + 1..] {
                    trace.push(format!("{label} was not started."));
                }
                failure = Some(error);
                break;
            }
        }
        // Dropping each Command closes the parent's copies of its child endpoints.
    }

    let mut workers = Vec::new();
    if failure.is_none() {
        // shortcut: one blocking worker per pipe, revisit for pipelines with many stages.
        for (index, (source, destination, counts_lines)) in pipes.drain(..).enumerate() {
            let worker = thread::Builder::new().spawn(move || {
                let mut stats = PipeStats::default();
                let result = relay_pipe(source, destination, capture_preview, &mut stats);
                (stats, result, counts_lines)
            });
            match worker {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    trace.push(format!(
                        "Could not start forwarding for pipe {}.",
                        index + 1
                    ));
                    failure = Some(error);
                    break;
                }
            }
        }
    }
    drop(pipes);

    if failure.is_some() && !children.is_empty() {
        trace.push("Minish requested termination of the programs already started.".into());
        for child in &mut children {
            let _ = child.kill();
        }
    }

    for (index, worker) in workers.into_iter().enumerate() {
        trace.push(format!(
            "Pipe {} ({} to {}).",
            index + 1,
            programs[index],
            programs[index + 1],
        ));
        match worker.join() {
            Ok((stats, result, counts_lines)) => {
                trace.push(format!(
                    "Bytes written to the pipe: {}. Newlines written: {}.",
                    stats.bytes, stats.newlines,
                ));
                match result {
                    Ok(true) => trace.push(
                        "The destination closed its input before Minish finished forwarding."
                            .into(),
                    ),
                    Ok(false) => {}
                    Err(error) => {
                        trace.push(format!("Forwarding failed: {error}."));
                        failure.get_or_insert(error);
                    }
                }
                if !stats.preview.is_empty() {
                    trace.push(format!(
                        "First {} bytes: {}",
                        stats.preview.len(),
                        stats.preview.escape_ascii(),
                    ));
                }
                if counts_lines {
                    trace.push("wc -l counts newline characters in its input.".into());
                }
            }
            Err(_) => {
                let error = io::Error::other("pipe forwarding worker stopped unexpectedly");
                trace.push(error.to_string());
                failure.get_or_insert(error);
            }
        }
    }
    for (mut child, label) in children.into_iter().zip(labels) {
        if let Err(error) = wait(&mut child, &label, trace) {
            failure.get_or_insert(error);
        }
    }
    failure.map_or(Ok(()), Err)
}

fn start(command: &mut Command, label: &str, trace: &mut Vec<String>) -> io::Result<Child> {
    command.spawn().inspect_err(|_| {
        trace.push(format!("{label} could not start."));
    })
}

fn wait(child: &mut Child, label: &str, trace: &mut Vec<String>) -> io::Result<()> {
    let status = child.wait().inspect_err(|error| {
        trace.push(format!(
            "Could not obtain the exit status for {label}: {error}."
        ));
    })?;
    #[cfg(unix)]
    if status.signal() == Some(libc::SIGINT) {
        trace.push(format!("{label} was interrupted by SIGINT."));
        return Ok(());
    }
    if let Some(code) = status.code() {
        trace.push(format!("{label} exited with code {code}."));
    } else {
        trace.push(format!("{label} was terminated ({status})."));
    }
    Ok(())
}

fn relay_pipe(
    mut source: io::PipeReader,
    mut destination: io::PipeWriter,
    capture_preview: bool,
    stats: &mut PipeStats,
) -> io::Result<bool> {
    let mut buffer = [0; 8192];
    loop {
        let count = match source.read(&mut buffer) {
            Ok(0) => return Ok(false),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let mut data = &buffer[..count];
        while !data.is_empty() {
            let written = match destination.write(data) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(written) => written,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(true),
                Err(error) => return Err(error),
            };
            let (sent, remaining) = data.split_at(written);
            stats.bytes += written as u64;
            stats.newlines += sent.iter().filter(|&&byte| byte == b'\n').count() as u64;
            if capture_preview {
                // shortcut: keep a fixed-size preview, add a per-command limit if needed.
                let preview_room = 256 - stats.preview.len();
                stats
                    .preview
                    .extend_from_slice(&sent[..sent.len().min(preview_room)]);
            }
            data = remaining;
        }
    }
}

fn change_directory(command: &Command) -> io::Result<()> {
    let mut args = command.get_args();
    let directory = args.next();
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: cd [directory]",
        ));
    }

    let home;
    let directory = match directory {
        Some(directory) => Path::new(directory),
        None => {
            home = env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, "cd: HOME is unset or empty")
                })?;
            Path::new(&home)
        }
    };
    env::set_current_dir(directory).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cd: {}: {error}", directory.display()),
        )
    })
}

fn parse(line: &str) -> io::Result<Vec<Command>> {
    let mut commands = Vec::new();
    let mut words = Vec::new();
    let mut word = None::<String>;
    let mut quote = None;

    // shortcut: quotes preserve text literally, add escape handling when needed.
    for character in line.chars() {
        match quote {
            Some(delimiter) if character == delimiter => quote = None,
            Some(_) => word.get_or_insert_with(String::new).push(character),
            None if matches!(character, '\'' | '"') => {
                quote = Some(character);
                word.get_or_insert_with(String::new);
            }
            None if character == '|' || character.is_whitespace() => {
                words.extend(word.take());
                if character == '|' {
                    commands.push(command(std::mem::take(&mut words)).ok_or_else(invalid_pipe)?);
                }
            }
            None => word.get_or_insert_with(String::new).push(character),
        }
    }
    if quote.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unclosed quote",
        ));
    }
    words.extend(word);

    match command(words) {
        Some(last) => commands.push(last),
        None if !commands.is_empty() => return Err(invalid_pipe()),
        None => {}
    }
    Ok(commands)
}

fn command(words: Vec<String>) -> Option<Command> {
    let mut words = words.into_iter();
    let mut command = Command::new(words.next()?);
    command.args(words);
    Some(command)
}

fn invalid_pipe() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "expected a command on either side of each pipe",
    )
}
