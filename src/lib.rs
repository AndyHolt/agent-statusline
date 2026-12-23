//! Fast, configurable status lines for coding agents.

pub mod error;
pub mod input;
pub mod render;
pub mod session;

/// Line printed when the agent's data cannot be read at all.
///
/// The wording says what happened without implying the session has no data.
pub const DEGRADED_LINE: &str = "statusline: [could not read data]";

/// A coding agent whose status line payload can be rendered.
// `EnumIter` lets tests cover every variant without a hand-kept list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(strum::EnumIter))]
pub enum Agent {
    /// Claude Code.
    Claude,
    /// Antigravity (`agy`).
    Agy,
}

/// Renders the status line for a raw payload from `agent`.
///
/// Input that is not UTF-8 or not a JSON object yields [`DEGRADED_LINE`];
/// valid objects with missing fields render per-segment fallbacks instead.
#[must_use]
pub fn status_line(agent: Agent, input: &[u8], now: u64, style: &render::Style) -> String {
    let parse = match agent {
        Agent::Claude => input::claude::parse,
        Agent::Agy => input::agy::parse,
    };
    std::str::from_utf8(input)
        .ok()
        .and_then(|text| parse(text).ok())
        .map_or_else(
            || DEGRADED_LINE.to_owned(),
            |session| render::render(&session, now, style),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use render::Style;
    use strum::IntoEnumIterator;

    #[test]
    fn unreadable_input_degrades() {
        let style = Style::default();
        let cases: [&[u8]; 6] = [
            b"",
            b"   ",
            b"{not json",
            b"[1]",
            b"null",
            &[0xff, 0xfe, b'{'],
        ];
        for agent in Agent::iter() {
            for case in cases {
                assert_eq!(
                    status_line(agent, case, 0, &style),
                    DEGRADED_LINE,
                    "{agent:?}"
                );
            }
        }
    }

    #[test]
    fn empty_object_renders_fallbacks_not_degraded_line() {
        for agent in Agent::iter() {
            let line = status_line(agent, b"{}", 0, &Style::default());
            assert_ne!(line, DEGRADED_LINE);
            assert!(line.contains("not known"), "{line}");
        }
    }

    #[test]
    fn agents_render_their_own_payload_shape() {
        let style = Style::default();
        let agy = include_bytes!("../fixtures/agy-statusline.json");
        assert_eq!(
            status_line(Agent::Agy, agy, 0, &style),
            "Gemini Carbon (Medium) | 15.2k / 1M (1%)"
        );
        // The shared fields parse alike, but only Claude has a cache segment.
        assert_eq!(
            status_line(Agent::Claude, agy, 0, &style),
            "Gemini Carbon (Medium) | 15.2k / 1M (1%) | no cache yet"
        );
    }
}
