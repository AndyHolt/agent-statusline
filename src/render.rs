//! Renders a [`Session`] as a single status line.
//!
//! Pure: the clock is passed in, nothing is read from the environment.
//! Every segment is always present; unknown data renders as an explicit
//! fallback, never as a zero (see `docs/design.md`).

use crate::session::{Context, Session};

/// Text between segments.
const SEPARATOR: &str = " | ";

/// Model segment when no label is known.
const MODEL_UNKNOWN: &str = "Model not known";
/// Context segment when neither used nor window is known.
const CONTEXT_UNKNOWN: &str = "Context not known";
/// Placeholder for a single unknown context figure.
const UNKNOWN_FIGURE: &str = "?";

/// How the line is presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// Whether to emit ANSI colour.
    pub colour: bool,
}

/// Renders the status line for `session`.
#[must_use]
pub fn render(session: &Session, _now: u64, _style: &Style) -> String {
    [model_segment(session), context_segment(session.context)].join(SEPARATOR)
}

fn model_segment(session: &Session) -> String {
    session
        .model
        .clone()
        .unwrap_or_else(|| MODEL_UNKNOWN.to_owned())
}

fn context_segment(context: Context) -> String {
    match (context.used, context.window) {
        (None, None) => CONTEXT_UNKNOWN.to_owned(),
        (Some(used), None) => format!("{} / {UNKNOWN_FIGURE}", compact(used)),
        (None, Some(window)) => format!("{UNKNOWN_FIGURE} / {}", compact(window)),
        (Some(used), Some(window)) => {
            let figures = format!("{} / {}", compact(used), compact(window));
            match percentage(used, window) {
                Some(percent) => format!("{figures} ({percent}%)"),
                None => figures,
            }
        }
    }
}

/// Used over window as a rounded whole percentage; `None` for a zero window,
/// where the ratio is undefined.
fn percentage(used: u64, window: u64) -> Option<u128> {
    let window = u128::from(window);
    (window != 0).then(|| (u128::from(used) * 100 + window / 2) / window)
}

/// Formats a token count compactly: `850`, `15.5k`, `200k`, `1M`.
fn compact(tokens: u64) -> String {
    if tokens < 1_000 {
        return tokens.to_string();
    }
    // Round to one decimal place of the unit, in integer arithmetic.
    let thousands_tenths = tokens.saturating_add(50) / 100;
    if thousands_tenths < 10_000 {
        return with_unit(thousands_tenths, 'k');
    }
    with_unit(tokens.saturating_add(50_000) / 100_000, 'M')
}

fn with_unit(tenths: u64, unit: char) -> String {
    let (whole, fraction) = (tenths / 10, tenths % 10);
    if fraction == 0 {
        format!("{whole}{unit}")
    } else {
        format!("{whole}.{fraction}{unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::claude;

    fn line(payload: &str) -> String {
        let session = claude::parse(payload).expect("valid payload");
        render(&session, 0, &Style::default())
    }

    #[test]
    fn compact_formats_boundaries() {
        for (tokens, expected) in [
            (0, "0"),
            (999, "999"),
            (1_000, "1k"),
            (15_500, "15.5k"),
            (15_549, "15.5k"),
            (15_550, "15.6k"),
            (200_000, "200k"),
            (999_949, "999.9k"),
            (999_950, "1M"),
            (1_000_000, "1M"),
            (1_500_000, "1.5M"),
        ] {
            assert_eq!(compact(tokens), expected, "{tokens}");
        }
    }

    #[test]
    fn compact_does_not_overflow() {
        assert!(compact(u64::MAX).ends_with('M'));
    }

    #[test]
    fn model_and_context_lines() {
        let cases = [
            (
                r#"{"model":{"display_name":"Opus"},"context_window":{"total_input_tokens":15500,"context_window_size":200000}}"#,
                "Opus | 15.5k / 200k (8%)",
            ),
            ("{}", "Model not known | Context not known"),
            (
                r#"{"model":{"id":"claude-x"},"context_window":{"context_window_size":200000}}"#,
                "claude-x | ? / 200k",
            ),
            (
                r#"{"context_window":{"total_input_tokens":15500}}"#,
                "Model not known | 15.5k / ?",
            ),
            (
                r#"{"context_window":{"total_input_tokens":null,"context_window_size":null}}"#,
                "Model not known | Context not known",
            ),
            // Explicit zeros are values, not unknowns.
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":200000}}"#,
                "Model not known | 0 / 200k (0%)",
            ),
            // A zero window has no defined percentage.
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":0}}"#,
                "Model not known | 0 / 0",
            ),
            (
                r#"{"context_window":{"total_input_tokens":300000,"context_window_size":200000}}"#,
                "Model not known | 300k / 200k (150%)",
            ),
            (
                r#"{"context_window":{"total_input_tokens":1,"context_window_size":0}}"#,
                "Model not known | 1 / 0",
            ),
        ];
        for (payload, expected) in cases {
            assert_eq!(line(payload), expected, "{payload}");
        }
    }
}
