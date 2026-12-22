//! Adapter for the Claude Code status line payload.
//!
//! The payload is untrusted and evolves between versions, so every field is
//! optional, unknown fields are ignored and values of the wrong type are
//! treated as unknown rather than failing the whole parse. Field semantics are
//! recorded in `docs/design.md`.

use num_traits::ToPrimitive;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::error::Error;
use crate::session::{CacheState, Context, Session};

/// Deserialises a field, mapping a value of the wrong type to `None`.
fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).ok())
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Payload {
    #[serde(deserialize_with = "lenient")]
    model: Option<Model>,
    #[serde(deserialize_with = "lenient")]
    context_window: Option<ContextWindow>,
    #[serde(deserialize_with = "lenient")]
    prompt_cache: Option<PromptCache>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Model {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    display_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ContextWindow {
    #[serde(deserialize_with = "lenient_u64")]
    context_window_size: Option<u64>,
    #[serde(deserialize_with = "lenient_u64")]
    total_input_tokens: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PromptCache {
    #[serde(deserialize_with = "lenient")]
    warm: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    caching_observed: Option<bool>,
    #[serde(deserialize_with = "lenient_u64")]
    expires_at: Option<u64>,
}

/// Parses a Claude Code status line payload into a [`Session`].
///
/// # Errors
///
/// Returns an error when the input is not a JSON object. Missing, `null` or
/// mistyped fields are not errors; they become unknown values.
pub fn parse(input: &str) -> Result<Session, Error> {
    let value: Value = serde_json::from_str(input)?;
    if !value.is_object() {
        return Err(Error::NotAnObject);
    }
    // The payload type tolerates any field shape, so this only fails on
    // non-objects, which are rejected above.
    let payload = Payload::deserialize(value)?;
    Ok(payload.into_session())
}

/// Deserialises a non-negative whole number, mapping anything else to `None`.
fn lenient_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(non_negative_integer(&Value::deserialize(deserializer)?))
}

/// A non-negative whole number, or `None`. Accepts integral floats such as
/// `15500.0` (the payload is read permissively); never clamps or truncates.
fn non_negative_integer(value: &Value) -> Option<u64> {
    let number = value.as_number()?;
    if let Some(n) = number.as_u64() {
        return Some(n);
    }
    let f = number.as_f64()?;
    // `to_u64` rejects NaN, infinities, negatives and overflow, but truncates
    // fractions, so those are excluded first. NaN and infinities have no
    // fractional part to compare and fall out here too.
    if f.fract() == 0.0 { f.to_u64() } else { None }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.is_empty())
}

impl Payload {
    fn into_session(self) -> Session {
        let model = self
            .model
            .and_then(|m| non_empty(m.display_name).or_else(|| non_empty(m.id)));

        let context = self
            .context_window
            .map_or_else(Context::default, |c| Context {
                used: c.total_input_tokens,
                window: c.context_window_size,
            });

        let cache = self.prompt_cache.map_or(CacheState::Unknown, |c| {
            if c.caching_observed == Some(false) {
                CacheState::NotObserved
            } else if c.warm == Some(true) {
                CacheState::Warm {
                    expires_at: c.expires_at,
                }
            } else {
                CacheState::Cold
            }
        });

        Session {
            model,
            context,
            cache,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = include_str!("../../fixtures/claude-statusline.json");

    fn session(json: &str) -> Session {
        parse(json).expect("valid JSON object")
    }

    #[test]
    fn full_fixture() {
        assert_eq!(
            session(FULL),
            Session {
                model: Some(String::from("Opus")),
                context: Context {
                    used: Some(15_500),
                    window: Some(200_000)
                },
                cache: CacheState::Warm {
                    expires_at: Some(4_102_444_800)
                },
            }
        );
    }

    #[test]
    fn model_cases() {
        let cases = [
            ("{}", None),
            (r#"{"model":null}"#, None),
            (r#"{"model":{}}"#, None),
            (r#"{"model":"Opus"}"#, None),
            (r#"{"model":{"display_name":null,"id":null}}"#, None),
            (
                r#"{"model":{"display_name":"Opus"}}"#,
                Some(String::from("Opus")),
            ),
            (
                r#"{"model":{"id":"claude-x"}}"#,
                Some(String::from("claude-x")),
            ),
            (
                r#"{"model":{"display_name":null,"id":"claude-x"}}"#,
                Some(String::from("claude-x")),
            ),
            (
                r#"{"model":{"display_name":"","id":"claude-x"}}"#,
                Some(String::from("claude-x")),
            ),
            (r#"{"model":{"display_name":"","id":""}}"#, None),
            (
                r#"{"model":{"display_name":7,"id":"claude-x"}}"#,
                Some(String::from("claude-x")),
            ),
            (
                r#"{"model":{"display_name":"Opus","id":"claude-x"}}"#,
                Some(String::from("Opus")),
            ),
        ];
        for (json, expected) in cases {
            assert_eq!(session(json).model, expected, "{json}");
        }
    }

    #[test]
    fn context_cases() {
        let ctx = |used, window| Context { used, window };
        let cases = [
            ("{}", ctx(None, None)),
            (r#"{"context_window":null}"#, ctx(None, None)),
            (r#"{"context_window":[]}"#, ctx(None, None)),
            (r#"{"context_window":{}}"#, ctx(None, None)),
            (
                r#"{"context_window":{"total_input_tokens":null,"context_window_size":null}}"#,
                ctx(None, None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":0}}"#,
                ctx(Some(0), Some(0)),
            ),
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":200000}}"#,
                ctx(Some(0), Some(200_000)),
            ),
            (
                r#"{"context_window":{"context_window_size":200000}}"#,
                ctx(None, Some(200_000)),
            ),
            (
                r#"{"context_window":{"total_input_tokens":5}}"#,
                ctx(Some(5), None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":15500.0,"context_window_size":2e5}}"#,
                ctx(Some(15_500), Some(200_000)),
            ),
            (
                r#"{"context_window":{"total_input_tokens":-1,"context_window_size":1.5}}"#,
                ctx(None, None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":"5","context_window_size":true}}"#,
                ctx(None, None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":1e30,"context_window_size":18446744073709551615}}"#,
                ctx(None, Some(u64::MAX)),
            ),
            // 2^64 is the first float that does not fit in a `u64`.
            (
                r#"{"context_window":{"total_input_tokens":18446744073709551616.0,"context_window_size":1.5}}"#,
                ctx(None, None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":-0.0}}"#,
                ctx(Some(0), None),
            ),
        ];
        for (json, expected) in cases {
            assert_eq!(session(json).context, expected, "{json}");
        }
    }

    #[test]
    fn cache_cases() {
        let warm = |expires_at| CacheState::Warm { expires_at };
        let cases = [
            ("{}", CacheState::Unknown),
            (r#"{"prompt_cache":null}"#, CacheState::Unknown),
            (r#"{"prompt_cache":"x"}"#, CacheState::Unknown),
            (
                r#"{"prompt_cache":{"warm":true,"caching_observed":true,"expires_at":100}}"#,
                warm(Some(100)),
            ),
            (
                r#"{"prompt_cache":{"warm":true,"caching_observed":true,"ttl":"1h","expires_at":100}}"#,
                warm(Some(100)),
            ),
            (
                r#"{"prompt_cache":{"warm":true,"caching_observed":true,"expires_at":null}}"#,
                warm(None),
            ),
            (r#"{"prompt_cache":{"warm":true}}"#, warm(None)),
            (
                r#"{"prompt_cache":{"warm":true,"expires_at":0}}"#,
                warm(Some(0)),
            ),
            (
                r#"{"prompt_cache":{"warm":true,"expires_at":-5}}"#,
                warm(None),
            ),
            (
                r#"{"prompt_cache":{"warm":false,"caching_observed":true,"expires_at":null}}"#,
                CacheState::Cold,
            ),
            (
                r#"{"prompt_cache":{"warm":false,"caching_observed":false}}"#,
                CacheState::NotObserved,
            ),
            (
                r#"{"prompt_cache":{"warm":true,"caching_observed":false}}"#,
                CacheState::NotObserved,
            ),
            (r#"{"prompt_cache":{}}"#, CacheState::Cold),
            (
                r#"{"prompt_cache":{"warm":null,"caching_observed":null,"expires_at":null}}"#,
                CacheState::Cold,
            ),
            (r#"{"prompt_cache":{"warm":"yes"}}"#, CacheState::Cold),
        ];
        for (json, expected) in cases {
            assert_eq!(session(json).cache, expected, "{json}");
        }
    }

    #[test]
    fn edge_case_fixtures() {
        let ctx = |used| Context {
            used: Some(used),
            window: Some(200_000),
        };
        let warm = CacheState::Warm {
            expires_at: Some(4_102_444_800),
        };
        let cases = [
            (
                include_str!("../../fixtures/claude-cold-cache.json"),
                ctx(15_500),
                CacheState::Cold,
            ),
            (
                include_str!("../../fixtures/claude-no-cache-yet.json"),
                ctx(0),
                CacheState::Unknown,
            ),
            (
                include_str!("../../fixtures/claude-caching-not-observed.json"),
                ctx(15_500),
                CacheState::NotObserved,
            ),
            (
                include_str!("../../fixtures/claude-post-compact.json"),
                ctx(0),
                warm,
            ),
            (
                include_str!("../../fixtures/claude-one-hour-ttl.json"),
                ctx(15_500),
                warm,
            ),
        ];
        for (json, context, cache) in cases {
            let parsed = session(json);
            assert_eq!(parsed.model.as_deref(), Some("Opus"));
            assert_eq!(parsed.context, context);
            assert_eq!(parsed.cache, cache);
        }
    }

    #[test]
    fn empty_object_is_entirely_unknown() {
        assert_eq!(session("{}"), Session::default());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json =
            r#"{"future":{"a":1},"model":{"display_name":"Opus","extra":[1]},"version":"9"}"#;
        assert_eq!(session(json).model, Some(String::from("Opus")));
    }

    #[test]
    fn rejects_non_objects_and_malformed_json() {
        for json in [
            "", "   ", "{", "nope", "[]", "null", "5", "\"x\"", "{\"a\":",
        ] {
            assert!(parse(json).is_err(), "{json:?}");
        }
    }
}
