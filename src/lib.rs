//! Fast, configurable status lines for coding agents.

pub mod error;
pub mod input;
pub mod render;
pub mod session;

/// Line printed when the agent's data cannot be read at all.
///
/// The wording says what happened without implying the session has no data.
pub const DEGRADED_LINE: &str = "statusline: [could not read data]";

/// Renders the status line for a raw Claude Code payload.
///
/// Input that is not UTF-8 or not a JSON object yields [`DEGRADED_LINE`];
/// valid objects with missing fields render per-segment fallbacks instead.
#[must_use]
pub fn status_line_claude(input: &[u8], now: u64, style: &render::Style) -> String {
    std::str::from_utf8(input)
        .ok()
        .and_then(|text| input::claude::parse(text).ok())
        .map_or_else(
            || DEGRADED_LINE.to_owned(),
            |session| render::render(&session, now, style),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use render::Style;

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
        for case in cases {
            assert_eq!(status_line_claude(case, 0, &style), DEGRADED_LINE);
        }
    }

    #[test]
    fn empty_object_renders_fallbacks_not_degraded_line() {
        let line = status_line_claude(b"{}", 0, &Style::default());
        assert_ne!(line, DEGRADED_LINE);
        assert!(line.contains("not known"), "{line}");
    }
}
