//! Thin binary wrapper: arguments, stdin, the clock and stdout only.

use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use agent_statusline::render::Style;
use agent_statusline::{Agent, DEGRADED_LINE};
use anyhow::Context;
use clap::{Parser, ValueEnum};

/// Largest payload read from stdin. Real payloads are a few kilobytes.
const MAX_INPUT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum AgentKind {
    /// Claude Code status line JSON.
    Claude,
    /// Antigravity (`agy`) status line JSON.
    #[value(alias = "antigravity")]
    Agy,
}

impl From<AgentKind> for Agent {
    fn from(kind: AgentKind) -> Self {
        match kind {
            AgentKind::Claude => Self::Claude,
            AgentKind::Agy => Self::Agy,
        }
    }
}

/// Render a status line for a coding agent from its JSON session on stdin.
#[derive(Debug, Parser)]
#[command(version)]
struct Args {
    /// Coding agent that produced the input.
    #[arg(short, long, value_enum, default_value_t = AgentKind::Claude)]
    agent: AgentKind,

    /// Disable ANSI colour (also disabled when `NO_COLOR` is set and not empty).
    #[arg(long)]
    no_color: bool,
}

/// Reads at most [`MAX_INPUT_BYTES`] from stdin; `None` means it was larger.
fn read_stdin() -> anyhow::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut buf)
        .context("failed to read stdin")?;
    Ok((buf.len() as u64 <= MAX_INPUT_BYTES).then_some(buf))
}

fn build_line(args: &Args) -> anyhow::Result<String> {
    let Some(input) = read_stdin()? else {
        eprintln!("agent-statusline: input exceeds {MAX_INPUT_BYTES} bytes");
        return Ok(DEGRADED_LINE.to_owned());
    };
    // A flag wins over the environment; the default is colour on.
    let no_color_env = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let style = Style {
        colour: !args.no_color && !no_color_env,
    };
    // A clock before the epoch is treated as the epoch rather than an error.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(agent_statusline::status_line(
        args.agent.into(),
        &input,
        now,
        &style,
    ))
}

fn main() -> ExitCode {
    let args = Args::parse();
    let line = build_line(&args).unwrap_or_else(|err| {
        eprintln!("agent-statusline: {err:#}");
        DEGRADED_LINE.to_owned()
    });
    // The status line is best effort: a closed stdout must not turn into a failure.
    let _ = writeln!(io::stdout().lock(), "{line}");
    ExitCode::SUCCESS
}
