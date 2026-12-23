//! Renders a [`Session`] as a single status line.
//!
//! Pure: the clock is passed in, nothing is read from the environment.
//! Segments are always present, except the cache segment for agents that have
//! no cache state to report; unknown data renders as an explicit fallback,
//! never as a zero (see `docs/design.md`).

use crate::session::{CacheState, Context, Session};

/// Text between segments.
const SEPARATOR: &str = " | ";

/// Model segment when no label is known.
const MODEL_UNKNOWN: &str = "Model not known";
/// Context segment when neither used nor window is known.
const CONTEXT_UNKNOWN: &str = "Context not known";
/// Placeholder for a single unknown figure.
const UNKNOWN_FIGURE: &str = "?";
/// Cache segment when the agent has not reported cache data yet.
const CACHE_NONE_YET: &str = "no cache yet";
/// Cache segment when caching is off or not reported by the provider.
const CACHE_NOT_OBSERVED: &str = "n/a";
/// Cache segment when the cache has expired. Symbols are not colour, so they
/// are shown regardless of `NO_COLOR`.
const CACHE_COLD: &str = "❄️ cold";
/// Prefix for a warm cache.
const CACHE_HOT: &str = "🔥";

/// Remaining seconds below which the cache is a warning rather than healthy.
const CACHE_WARNING_BELOW: u64 = 120;
/// Remaining seconds below which the cache is critical rather than a warning.
const CACHE_CRITICAL_BELOW: u64 = 30;

/// Context usage (whole percent) from which the context is a warning.
const CONTEXT_WARNING_FROM: u128 = 70;
/// Context usage (whole percent) from which the context is critical.
const CONTEXT_CRITICAL_FROM: u128 = 90;

/// What a coloured piece of text means, independent of how it is drawn.
///
/// Segments choose a tone; only [`Tone::sgr`] knows the actual colours, so a
/// different scheme or user configuration changes one mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// All is well.
    Healthy,
    /// Needs attention soon.
    Warning,
    /// Needs attention now.
    Critical,
    /// De-emphasised: nothing to act on.
    Muted,
}

impl Tone {
    /// ANSI SGR parameter for the default colour scheme.
    const fn sgr(self) -> &'static str {
        match self {
            Self::Healthy => "32",
            Self::Warning => "33",
            Self::Critical => "31",
            Self::Muted => "2",
        }
    }
}

/// How the line is presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// Whether to emit ANSI colour.
    pub colour: bool,
}

/// Renders the status line for `session`.
#[must_use]
pub fn render(session: &Session, now: u64, style: &Style) -> String {
    [
        Some(model_segment(session)),
        Some(context_segment(session.context, *style)),
        cache_segment(session.cache, now, *style),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(SEPARATOR)
}

fn model_segment(session: &Session) -> String {
    session
        .model
        .clone()
        .unwrap_or_else(|| MODEL_UNKNOWN.to_owned())
}

fn context_segment(context: Context, style: Style) -> String {
    match (context.used, context.window) {
        (None, None) => CONTEXT_UNKNOWN.to_owned(),
        (Some(used), None) => format!("{} / {UNKNOWN_FIGURE}", compact(used)),
        (None, Some(window)) => format!("{UNKNOWN_FIGURE} / {}", compact(window)),
        (Some(used), Some(window)) => {
            let figures = format!("{} / {}", compact(used), compact(window));
            match percentage(used, window) {
                Some(percent) => paint(
                    &format!("{figures} ({percent}%)"),
                    context_tone(percent),
                    style,
                ),
                None => figures,
            }
        }
    }
}

/// Tone for a context that is `percent` full. Judged on the displayed
/// (rounded) figure so the colour never disagrees with the number.
const fn context_tone(percent: u128) -> Tone {
    if percent >= CONTEXT_CRITICAL_FROM {
        Tone::Critical
    } else if percent >= CONTEXT_WARNING_FROM {
        Tone::Warning
    } else {
        Tone::Healthy
    }
}

/// Wraps `text` in the colour for `tone` when colour is on.
fn paint(text: &str, tone: Tone, style: Style) -> String {
    if style.colour {
        format!("\x1b[{}m{text}\x1b[0m", tone.sgr())
    } else {
        text.to_owned()
    }
}

/// Tone for a countdown with `remaining` seconds left.
const fn countdown_tone(remaining: u64) -> Tone {
    if remaining < CACHE_CRITICAL_BELOW {
        Tone::Critical
    } else if remaining < CACHE_WARNING_BELOW {
        Tone::Warning
    } else {
        Tone::Healthy
    }
}

/// The cache segment, or `None` when the agent has no cache state to show.
fn cache_segment(cache: CacheState, now: u64, style: Style) -> Option<String> {
    let text = match cache {
        CacheState::NotApplicable => return None,
        CacheState::Unknown => CACHE_NONE_YET.to_owned(),
        CacheState::NotObserved => CACHE_NOT_OBSERVED.to_owned(),
        CacheState::Cold => paint(CACHE_COLD, Tone::Muted, style),
        CacheState::Warm { expires_at: None } => format!("{CACHE_HOT} {UNKNOWN_FIGURE}"),
        // Expiry at or before now means cold even if the agent still says warm.
        CacheState::Warm {
            expires_at: Some(expires_at),
        } if expires_at <= now => paint(CACHE_COLD, Tone::Muted, style),
        CacheState::Warm {
            expires_at: Some(expires_at),
        } => {
            let remaining = expires_at - now;
            let text = format!("{CACHE_HOT} {}", countdown(remaining));
            paint(&text, countdown_tone(remaining), style)
        }
    };
    Some(text)
}

/// Formats seconds as `m:ss`, or `h:mm:ss` from one hour.
fn countdown(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 {
        format!("{minutes}:{seconds:02}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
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
    fn countdown_formats_boundaries() {
        for (seconds, expected) in [
            (1, "0:01"),
            (59, "0:59"),
            (252, "4:12"),
            (3_599, "59:59"),
            (3_600, "1:00:00"),
            (3_725, "1:02:05"),
        ] {
            assert_eq!(countdown(seconds), expected, "{seconds}");
        }
    }

    #[test]
    fn cache_states() {
        const NOW: u64 = 1_000;
        let cases = [
            (CacheState::Unknown, "no cache yet"),
            (CacheState::NotObserved, "n/a"),
            (CacheState::Cold, "❄️ cold"),
            (CacheState::Warm { expires_at: None }, "🔥 ?"),
            (
                CacheState::Warm {
                    expires_at: Some(NOW + 252),
                },
                "🔥 4:12",
            ),
            (
                CacheState::Warm {
                    expires_at: Some(NOW + 1),
                },
                "🔥 0:01",
            ),
            // Expiring exactly now is cold, not "0:00 hot".
            (
                CacheState::Warm {
                    expires_at: Some(NOW),
                },
                "❄️ cold",
            ),
            (
                CacheState::Warm {
                    expires_at: Some(NOW - 1),
                },
                "❄️ cold",
            ),
            (
                CacheState::Warm {
                    expires_at: Some(0),
                },
                "❄️ cold",
            ),
            // One-hour TTL.
            (
                CacheState::Warm {
                    expires_at: Some(NOW + 3_600),
                },
                "🔥 1:00:00",
            ),
        ];
        for (cache, expected) in cases {
            assert_eq!(
                cache_segment(cache, NOW, Style::default()).as_deref(),
                Some(expected),
                "{cache:?}"
            );
        }
    }

    #[test]
    fn not_applicable_cache_omits_segment_and_separator() {
        assert_eq!(
            cache_segment(CacheState::NotApplicable, 0, Style::default()),
            None
        );
        let session = Session {
            model: Some(String::from("Gemini")),
            context: Context {
                used: Some(15_200),
                window: Some(1_048_576),
            },
            cache: CacheState::NotApplicable,
        };
        assert_eq!(
            render(&session, 0, &Style::default()),
            "Gemini | 15.2k / 1M (1%)"
        );
    }

    #[test]
    fn colour_off_emits_no_escapes() {
        let session = Session {
            cache: CacheState::Warm {
                expires_at: Some(500),
            },
            ..Session::default()
        };
        assert!(!render(&session, 0, &Style { colour: false }).contains('\x1b'));
    }

    #[test]
    fn context_colours() {
        let on = Style { colour: true };
        let context = |used| Context {
            used: Some(used),
            window: Some(1_000),
        };
        let cases = [
            (context(0), "\x1b[32m0 / 1k (0%)\x1b[0m"),
            (context(694), "\x1b[32m694 / 1k (69%)\x1b[0m"),
            (context(695), "\x1b[33m695 / 1k (70%)\x1b[0m"),
            (context(894), "\x1b[33m894 / 1k (89%)\x1b[0m"),
            (context(895), "\x1b[31m895 / 1k (90%)\x1b[0m"),
            (context(1_500), "\x1b[31m1.5k / 1k (150%)\x1b[0m"),
            // No percentage means no judgement, so no colour.
            (
                Context {
                    used: Some(5),
                    window: Some(0),
                },
                "5 / 0",
            ),
            (
                Context {
                    used: None,
                    window: Some(1_000),
                },
                "? / 1k",
            ),
            (Context::default(), "Context not known"),
        ];
        for (ctx, expected) in cases {
            assert_eq!(context_segment(ctx, on), expected, "{ctx:?}");
        }
    }

    #[test]
    fn cache_colours() {
        const NOW: u64 = 1_000;
        let on = Style { colour: true };
        let warm = |remaining| CacheState::Warm {
            expires_at: Some(NOW + remaining),
        };
        let cases = [
            (warm(121), "\x1b[32m🔥 2:01\x1b[0m"),
            (warm(120), "\x1b[32m🔥 2:00\x1b[0m"),
            (warm(119), "\x1b[33m🔥 1:59\x1b[0m"),
            (warm(30), "\x1b[33m🔥 0:30\x1b[0m"),
            (warm(29), "\x1b[31m🔥 0:29\x1b[0m"),
            (warm(1), "\x1b[31m🔥 0:01\x1b[0m"),
            (CacheState::Cold, "\x1b[2m❄️ cold\x1b[0m"),
            (
                CacheState::Warm {
                    expires_at: Some(NOW),
                },
                "\x1b[2m❄️ cold\x1b[0m",
            ),
            (CacheState::Unknown, "no cache yet"),
            (CacheState::NotObserved, "n/a"),
            (CacheState::Warm { expires_at: None }, "🔥 ?"),
        ];
        for (cache, expected) in cases {
            assert_eq!(
                cache_segment(cache, NOW, on).as_deref(),
                Some(expected),
                "{cache:?}"
            );
        }
    }

    #[test]
    fn full_line_from_fixtures() {
        let cases = [
            ("claude-cold-cache", "❄️ cold"),
            ("claude-no-cache-yet", "no cache yet"),
            ("claude-caching-not-observed", "n/a"),
        ];
        for (name, cache) in cases {
            let payload = std::fs::read_to_string(format!("fixtures/{name}.json")).unwrap();
            assert!(line(&payload).ends_with(&format!(" | {cache}")), "{name}");
        }
    }

    #[test]
    fn model_and_context_lines() {
        let cases = [
            (
                r#"{"model":{"display_name":"Opus"},"context_window":{"total_input_tokens":15500,"context_window_size":200000}}"#,
                "Opus | 15.5k / 200k (8%) | no cache yet",
            ),
            ("{}", "Model not known | Context not known | no cache yet"),
            (
                r#"{"model":{"id":"claude-x"},"context_window":{"context_window_size":200000}}"#,
                "claude-x | ? / 200k | no cache yet",
            ),
            (
                r#"{"context_window":{"total_input_tokens":15500}}"#,
                "Model not known | 15.5k / ? | no cache yet",
            ),
            (
                r#"{"context_window":{"total_input_tokens":null,"context_window_size":null}}"#,
                "Model not known | Context not known | no cache yet",
            ),
            // Explicit zeros are values, not unknowns.
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":200000}}"#,
                "Model not known | 0 / 200k (0%) | no cache yet",
            ),
            // A zero window has no defined percentage.
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":0}}"#,
                "Model not known | 0 / 0 | no cache yet",
            ),
            (
                r#"{"context_window":{"total_input_tokens":300000,"context_window_size":200000}}"#,
                "Model not known | 300k / 200k (150%) | no cache yet",
            ),
            (
                r#"{"context_window":{"total_input_tokens":1,"context_window_size":0}}"#,
                "Model not known | 1 / 0 | no cache yet",
            ),
        ];
        for (payload, expected) in cases {
            assert_eq!(line(payload), expected, "{payload}");
        }
    }
}
