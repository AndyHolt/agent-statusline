//! Fast, configurable status lines for coding agents.

pub mod error;
pub mod input;
pub mod render;
pub mod session;

/// Name of the crate, used in diagnostics.
#[must_use]
pub const fn name() -> &'static str {
    "agent-statusline"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_matches_package() {
        assert_eq!(name(), env!("CARGO_PKG_NAME"));
    }
}
