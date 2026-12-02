#![cfg(unix)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run_shell(input: &str) -> Output {
    run_shell_with_preview(input, false)
}

fn run_shell_with_preview(input: &str, preview: bool) -> Output {
    let mut shell = Command::new(env!("CARGO_BIN_EXE_minish"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("HOME", env!("CARGO_MANIFEST_DIR"))
        .env("MINISH_PIPE_PREVIEW", if preview { "1" } else { "0" })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = shell.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    shell.wait_with_output().unwrap()
}

#[test]
fn runs_commands_and_streams_a_large_pipe_until_eof() {
    let output = run_shell("echo hello\nseq 1 100000 | wc -l\n");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.lines().map(str::trim).collect::<Vec<_>>(),
        ["hello", "100000"]
    );
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
}

#[test]
fn recovers_when_a_pipe_is_invalid_or_a_command_cannot_start() {
    let output =
        run_shell("| echo unexpected\nseq 1 100000 | minish-command-does-not-exist\necho ok\n");
    assert_eq!(output.stdout, b"ok\n");
    assert_eq!(String::from_utf8(output.stderr).unwrap().lines().count(), 2);
    assert!(output.status.success());
}

#[test]
fn why_identifies_sigint_for_standalone_and_piped_programs() {
    let output = run_shell(
        "sh -c 'kill -INT $$'\nwhy\nsh -c 'kill -INT $$' | sh -c 'kill -INT $$'\nwhy\necho still here\n",
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("Program \"sh\" was interrupted by SIGINT.\n"));
    assert!(stdout.contains("Stage 2 program \"sh\" was interrupted by SIGINT."));
    assert!(stdout.contains("Stage 1 program \"sh\" was interrupted by SIGINT."));
    assert!(stdout.ends_with("still here\n"));
    assert!(output.stderr.is_empty());
    assert!(output.status.success());
}

#[test]
fn cd_changes_the_directory_for_following_commands() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let output = run_shell(
        "cd src\npwd | cat\ncd minish-missing-directory\ncd ../tests | cat\ncd .. extra\npwd\ncd\npwd\n",
    );
    let src = root.join("src");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        format!("{0}\n{0}\n{1}\n", src.display(), root.display())
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("cd: minish-missing-directory:"));
    assert!(stderr.contains("cd must run on its own"));
    assert!(stderr.contains("usage: cd [directory]"));
    assert!(output.status.success());
}

#[test]
fn quotes_preserve_spaces_pipes_and_empty_arguments() {
    let output = run_shell(
        r#"echo "halo | dunia"
printf '<%s>\n' pre" two"' words' "" 'a|b' "it's" 'say "hi"'|cat
echo "unclosed
echo 'unclosed
echo ok
"#,
    );
    assert_eq!(
        output.stdout,
        b"halo | dunia\n<pre two words>\n<>\n<a|b>\n<it's>\n<say \"hi\">\nok\n"
    );
    assert_eq!(
        output.stderr,
        b"minish: unclosed quote\nminish: unclosed quote\n"
    );
    assert!(output.status.success());
}

#[test]
fn why_reports_the_last_pipeline_with_a_bounded_escaped_preview() {
    let output = run_shell_with_preview(
        r#"why
echo "notes.txt" | wc -l
why
seq 1 100000 | wc -l
why
yes | head -n 1
why
printf '\377\033[31m\n' | wc -l
why
"#,
        true,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Run a command, then type why."));
    assert!(stdout.contains(
        "Pipeline with 2 stages.\nPipe 1 (\"echo\" to \"wc\").\nBytes written to the pipe: 10. Newlines written: 1."
    ));
    assert!(
        stdout.contains(
            "First 10 bytes: notes.txt\\n\nwc -l counts newline characters in its input."
        )
    );
    assert!(stdout.contains("Bytes written to the pipe: 588895. Newlines written: 100000."));
    assert!(stdout.contains("\nFirst 256 bytes: "));
    assert!(stdout.contains("\ny\n"));
    assert!(stdout.contains("The destination closed its input"));
    assert!(stdout.contains("First 7 bytes: \\xff\\x1b[31m\\n"));
    assert!(output.stderr.is_empty());
    assert!(output.status.success());
}

#[test]
fn why_replaces_the_previous_attempt_and_reports_failures_on_both_sides() {
    let output = run_shell(
        r#"echo "private-data" | wc -l
why
sh -c 'exit 7'
why

why
cd src
why
cd minish-missing-directory
why
minish-command-does-not-exist
why
minish-command-does-not-exist | cat
why
yes | minish-command-does-not-exist
why
sh -c 'exit 8' | sh -c 'exit 9'
why
echo "unfinished
why
"#,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains("private-data"));
    assert_eq!(stdout.matches("Bytes written to the pipe: 13.").count(), 1);
    assert_eq!(
        stdout.matches("Program \"sh\" exited with code 7.").count(),
        2
    );
    assert!(stdout.contains("cd changed the working directory from "));
    assert!(stdout.contains(
        "cd could not change the working directory.\nError: cd: minish-missing-directory:"
    ));
    assert!(stdout.contains("Program \"minish-command-does-not-exist\" could not start."));
    assert!(stdout.contains("Stage 1 program \"minish-command-does-not-exist\" could not start.\nStage 2 program \"cat\" was not started."));
    assert!(stdout.contains("Stage 2 program \"minish-command-does-not-exist\" could not start."));
    assert!(stdout.contains("Stage 1 program \"yes\" was terminated"));
    assert!(stdout.contains(
        "Stage 1 program \"sh\" exited with code 8.\nStage 2 program \"sh\" exited with code 9."
    ));
    assert!(stdout.ends_with(
        "Minish could not parse the command. No programs started.\nError: unclosed quote\n"
    ));
    assert!(output.status.success());
}

#[test]
fn why_reports_each_pipe_and_stage_in_a_longer_pipeline() {
    let output = run_shell(
        r#"printf 'fix\nfeat\n' | grep fix | wc -l
why
printf 'fix\nfeat\n' | grep missing | wc -l
why
seq 1 100000 | cat | cat | wc -l
yes | cat | head -n 1
"#,
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(
        "Pipe 1 (\"printf\" to \"grep\").\nBytes written to the pipe: 9. Newlines written: 2."
    ));
    assert!(stdout.contains(
        "Pipe 2 (\"grep\" to \"wc\").\nBytes written to the pipe: 4. Newlines written: 1."
    ));
    assert!(stdout.contains(
        "Pipe 2 (\"grep\" to \"wc\").\nBytes written to the pipe: 0. Newlines written: 0."
    ));
    assert!(stdout.contains("Stage 2 program \"grep\" exited with code 1."));
    assert_eq!(
        stdout
            .matches("Stage 3 program \"wc\" exited with code 0.")
            .count(),
        2
    );
    assert!(stdout.lines().any(|line| line.trim() == "100000"));
    assert!(stdout.ends_with("y\n"));
    assert!(output.stderr.is_empty());
    assert!(output.status.success());
}

#[test]
fn recovers_when_a_middle_stage_cannot_start_or_a_stage_is_empty() {
    let output = run_shell(
        "echo unexpected || cat\n\
         yes | minish-command-does-not-exist | cat\nwhy\n\
         echo unexpected | cd src | cat\nwhy\n\
         echo ok\n",
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains("unexpected"));
    assert!(stdout.contains("Stage 2 program \"minish-command-does-not-exist\" could not start."));
    assert!(stdout.contains("Stage 3 program \"cat\" was not started."));
    assert!(stdout.contains("Stage 1 program \"yes\" was terminated"));
    assert!(stdout.contains("Minish rejected the pipeline. No programs started."));
    assert!(stdout.ends_with("ok\n"));
    assert_eq!(String::from_utf8(output.stderr).unwrap().lines().count(), 3);
    assert!(output.status.success());
}
