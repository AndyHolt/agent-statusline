//! Runs the built binary with piped fixtures and a scrubbed environment.

use std::io::Write;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_agent-statusline");
const DEGRADED: &str = "statusline: [could not read data]";

struct Output {
    stdout: String,
    stderr: String,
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
        stderr: String::from_utf8(out.stderr).unwrap(),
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
fn bad_input_degrades_with_exit_zero() {
    let oversize = vec![b' '; 1024 * 1024 + 1];
    let cases: [(&str, &[u8]); 6] = [
        ("empty", b""),
        ("invalid utf-8", &[0xff, 0xfe, 0xfd]),
        ("malformed json", b"{\"model\": "),
        ("not an object", b"[1, 2]"),
        ("oversize", &oversize),
        ("json null", b"null"),
    ];
    for (name, input) in cases {
        let out = run(&[], &[], input);
        assert_eq!(out.code, Some(0), "{name}");
        assert_eq!(out.stdout, format!("{DEGRADED}\n"), "{name}");
    }
}

#[test]
fn oversize_input_explains_on_stderr_only() {
    let out = run(&[], &[], &vec![b' '; 1024 * 1024 + 1]);
    assert!(out.stderr.contains("exceeds"), "{}", out.stderr);
    assert!(!out.stdout.contains("exceeds"));
}

#[test]
fn missing_fields_render_fallbacks_not_degraded_line() {
    let out = run(&["--no-color"], &[], b"{}");
    assert_eq!(out.code, Some(0));
    assert_ne!(out.stdout.trim_end(), DEGRADED);
    assert!(out.stdout.contains("not known"), "{}", out.stdout);
}

#[test]
fn unsupported_agent_is_rejected() {
    let out = run(&["--agent", "pi"], &[], b"{}");
    assert_ne!(out.code, Some(0));
    assert_eq!(out.stdout, "");
}

#[test]
fn short_agent_flag_matches_long_flag() {
    let long = run(&["--agent", "claude", "--no-color"], &[], b"{}");
    let short = run(&["-a", "claude", "--no-color"], &[], b"{}");
    assert_eq!(short.code, Some(0));
    assert_eq!(short.stdout, long.stdout);
}

#[test]
fn agy_fixture_renders_without_cache_segment() {
    let payload = fixture("agy-statusline.json");
    for flag in [
        ["--agent", "agy"],
        ["-a", "agy"],
        ["--agent", "antigravity"],
    ] {
        let out = run(&[flag[0], flag[1], "--no-color"], &[], &payload);
        assert_eq!(out.code, Some(0), "{flag:?}");
        assert_eq!(
            out.stdout, "Gemini Carbon (Medium) | 15.2k / 1M (1%)\n",
            "{flag:?}"
        );
    }
}

#[test]
fn agy_edge_fixtures_render() {
    let cases = [
        (
            "agy-before-first-response.json",
            "Model not known | 0 / ?\n",
        ),
        (
            "agy-unknown-window.json",
            "Gemini Carbon (Medium) | 15.2k / ?\n",
        ),
        (
            "agy-large-context.json",
            "Gemini Carbon (Medium) | 240k / 1M (23%)\n",
        ),
    ];
    for (name, expected) in cases {
        let out = run(&["-a", "agy", "--no-color"], &[], &fixture(name));
        assert_eq!(out.code, Some(0), "{name}");
        assert_eq!(out.stdout, expected, "{name}");
    }
}

#[test]
fn agy_bad_input_degrades_with_exit_zero() {
    let oversize = vec![b' '; 1024 * 1024 + 1];
    let cases: [(&str, &[u8]); 5] = [
        ("empty", b""),
        ("invalid utf-8", &[0xff, 0xfe, 0xfd]),
        ("malformed json", b"{\"model\": "),
        ("not an object", b"[1, 2]"),
        ("oversize", &oversize),
    ];
    for (name, input) in cases {
        let out = run(&["-a", "agy"], &[], input);
        assert_eq!(out.code, Some(0), "{name}");
        assert_eq!(out.stdout, format!("{DEGRADED}\n"), "{name}");
    }
}

#[test]
fn agy_empty_object_renders_fallbacks() {
    let out = run(&["-a", "agy", "--no-color"], &[], b"{}");
    assert_eq!(out.code, Some(0));
    assert_eq!(out.stdout, "Model not known | Context not known\n");
}

#[test]
fn agy_honours_no_color_environment() {
    let payload = fixture("agy-large-context.json");
    assert!(run(&["-a", "agy"], &[], &payload).stdout.contains('\x1b'));
    assert!(
        !run(&["-a", "agy"], &[("NO_COLOR", "1")], &payload)
            .stdout
            .contains('\x1b')
    );
}
