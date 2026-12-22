//! Runs the built binary with piped fixtures and a scrubbed environment.

use std::io::Write;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_agent-statusline");

struct Output {
    stdout: String,
    code: Option<i32>,
}

fn run(args: &[&str], envs: &[(&str, &str)], stdin: &[u8]) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .env_clear()
        .envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The child may exit before reading everything; a broken pipe is fine.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    let out = child.wait_with_output().unwrap();
    Output {
        stdout: String::from_utf8(out.stdout).unwrap(),
        code: out.status.code(),
    }
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn renders_fixture_without_colour() {
    let out = run(&["--no-color"], &[], &fixture("claude-statusline.json"));
    assert_eq!(out.code, Some(0));
    assert!(out.stdout.starts_with("Opus"), "{}", out.stdout);
    assert!(out.stdout.contains("15.5k / 200k (8%)"), "{}", out.stdout);
    assert!(out.stdout.contains('🔥'), "{}", out.stdout);
    assert!(!out.stdout.contains('\x1b'));
    assert_eq!(out.stdout.matches('\n').count(), 1);
}

#[test]
fn cold_fixture_renders_cold() {
    let out = run(&["--no-color"], &[], &fixture("claude-cold-cache.json"));
    assert_eq!(out.code, Some(0));
    assert!(out.stdout.contains("cold"), "{}", out.stdout);
}

#[test]
fn colour_is_on_by_default_and_off_by_flag_or_environment() {
    let payload = fixture("claude-statusline.json");
    assert!(run(&[], &[], &payload).stdout.contains('\x1b'));
    assert!(!run(&["--no-color"], &[], &payload).stdout.contains('\x1b'));
    assert!(
        !run(&[], &[("NO_COLOR", "1")], &payload)
            .stdout
            .contains('\x1b')
    );
    // An empty NO_COLOR is ignored, per no-color.org.
    assert!(
        run(&[], &[("NO_COLOR", "")], &payload)
            .stdout
            .contains('\x1b')
    );
}

#[test]
fn missing_fields_render_fallbacks() {
    let out = run(&["--no-color"], &[], b"{}");
    assert_eq!(out.code, Some(0));
    assert!(out.stdout.contains("not known"), "{}", out.stdout);
}

#[test]
fn unsupported_input_kind_is_rejected() {
    let out = run(&["--input", "pi"], &[], b"{}");
    assert_ne!(out.code, Some(0));
    assert_eq!(out.stdout, "");
}
