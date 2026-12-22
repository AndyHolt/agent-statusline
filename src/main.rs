//! Thin binary wrapper: arguments, stdin, the clock and stdout only.

use std::io::{self, Read};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use agent_statusline::input::claude;
use agent_statusline::render::{self, Style};
use anyhow::{Context, bail};
use clap::{Parser, ValueEnum};

/// Largest payload read from stdin. Real payloads are a few kilobytes.
const MAX_INPUT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum InputKind {
    /// Claude Code status line JSON.
    Claude,
}

/// Render a status line for a coding agent from its JSON session on stdin.
#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    /// Agent that produced the input.
    #[arg(long, value_enum, default_value_t = InputKind::Claude)]
    input: InputKind,

    /// Disable ANSI colour (also disabled when `NO_COLOR` is set and not empty).
    #[arg(long)]
    no_color: bool,
}

/// Reads at most [`MAX_INPUT_BYTES`] from stdin.
fn read_stdin() -> anyhow::Result<String> {
    let mut buf = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut buf)
        .context("failed to read stdin")?;
    if buf.len() as u64 > MAX_INPUT_BYTES {
        bail!("input exceeds {MAX_INPUT_BYTES} bytes");
    }
    String::from_utf8(buf).context("input is not valid UTF-8")
}

fn run(args: &Args) -> anyhow::Result<String> {
    let input = read_stdin()?;
    // A flag wins over the environment; the default is colour on.
    let no_color_env = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let style = Style {
        colour: !args.no_color && !no_color_env,
    };
    // A clock before the epoch is treated as the epoch rather than an error.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let session = match args.input {
        InputKind::Claude => claude::parse(&input)?,
    };
    Ok(render::render(&session, now, &style))
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("agent-statusline: {err:#}");
            ExitCode::FAILURE
        }
    }
}
