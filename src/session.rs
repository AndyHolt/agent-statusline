//! Agent-agnostic session model produced by the input adapters.
//!
//! `None` always means "unknown", never a default. A present zero is a value.

/// Normalised view of an agent session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    /// Model label; `None` when the payload gave no usable name or id.
    pub model: Option<String>,
    /// Context window usage.
    pub context: Context,
    /// Prompt-cache state.
    pub cache: CacheState,
}

/// Context window usage in tokens, with each side independently known or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Context {
    /// Tokens currently in the context window.
    pub used: Option<u64>,
    /// Size of the context window.
    pub window: Option<u64>,
}

/// Prompt-cache state as reported by the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CacheState {
    /// The agent has not reported cache data yet.
    #[default]
    Unknown,
    /// Caching is off, or the provider does not report it.
    NotObserved,
    /// The agent has no prompt cache state to report, so there is no segment.
    NotApplicable,
    /// The cached prefix has expired or was never written.
    Cold,
    /// The cached prefix is within its TTL.
    Warm {
        /// Expiry in epoch seconds; `None` when the agent did not supply one.
        expires_at: Option<u64>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_session_is_entirely_unknown() {
        let session = Session::default();
        assert_eq!(session.model, None);
        assert_eq!(
            session.context,
            Context {
                used: None,
                window: None
            }
        );
        assert_eq!(session.cache, CacheState::Unknown);
    }

    #[test]
    fn zero_is_distinct_from_unknown() {
        let zero = Context {
            used: Some(0),
            window: Some(0),
        };
        assert_ne!(zero, Context::default());
        assert_ne!(Some(0), None::<u64>);
        assert_ne!(
            CacheState::Warm {
                expires_at: Some(0)
            },
            CacheState::Warm { expires_at: None }
        );
    }

    #[test]
    fn partial_context_is_representable() {
        let only_window = Context {
            used: None,
            window: Some(200_000),
        };
        assert_eq!(only_window.used, None);
        assert_eq!(only_window.window, Some(200_000));
    }
}
