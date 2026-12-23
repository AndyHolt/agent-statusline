//! Adapter for the Antigravity (`agy`) status line payload.
//!
//! Like the Claude adapter, every field is optional, unknown fields are
//! ignored and values of the wrong type are unknown rather than an error.
//! Antigravity differs in two ways, both recorded in `docs/design.md`: a
//! `context_window_size` of `0` means "unknown", and the payload has no prompt
//! cache expiry, so the session carries no cache segment.

use serde::Deserialize;
use serde_json::Value;

use super::lenient::{lenient, lenient_u64, non_empty};
use crate::error::Error;
use crate::session::{CacheState, Context, Session};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Payload {
    #[serde(deserialize_with = "lenient")]
    model: Option<Model>,
    #[serde(deserialize_with = "lenient")]
    context_window: Option<ContextWindow>,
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

/// Parses an Antigravity status line payload into a [`Session`].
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

impl Payload {
    fn into_session(self) -> Session {
        let model = self
            .model
            .and_then(|m| non_empty(m.display_name).or_else(|| non_empty(m.id)));

        let context = self
            .context_window
            .map_or_else(Context::default, |c| Context {
                used: c.total_input_tokens,
                // Unlike Claude, Antigravity documents `0` as "unknown".
                window: c.context_window_size.filter(|&size| size != 0),
            });

        Session {
            model,
            context,
            cache: CacheState::NotApplicable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(json: &str) -> Session {
        parse(json).expect("valid JSON object")
    }

    #[test]
    fn fixtures() {
        let ctx = |used, window| Context { used, window };
        let gemini = Some(String::from("Gemini Carbon (Medium)"));
        let cases = [
            (
                include_str!("../../fixtures/agy-statusline.json"),
                gemini.clone(),
                ctx(Some(15_194), Some(1_048_576)),
            ),
            (
                include_str!("../../fixtures/agy-before-first-response.json"),
                None,
                ctx(Some(0), None),
            ),
            (
                include_str!("../../fixtures/agy-first-response.json"),
                gemini.clone(),
                ctx(Some(14_736), Some(1_048_576)),
            ),
            (
                include_str!("../../fixtures/agy-unknown-window.json"),
                gemini.clone(),
                ctx(Some(15_194), None),
            ),
            (
                include_str!("../../fixtures/agy-large-context.json"),
                gemini,
                ctx(Some(240_000), Some(1_048_576)),
            ),
        ];
        for (json, model, context) in cases {
            let parsed = session(json);
            assert_eq!(parsed.model, model);
            assert_eq!(parsed.context, context);
            assert_eq!(parsed.cache, CacheState::NotApplicable);
        }
    }

    #[test]
    fn model_cases() {
        let label = |s: &str| Some(String::from(s));
        let cases = [
            ("{}", None),
            (r#"{"model":null}"#, None),
            (r#"{"model":{}}"#, None),
            (r#"{"model":"Gemini"}"#, None),
            (r#"{"model":{"display_name":null,"id":null}}"#, None),
            (r#"{"model":{"display_name":"Gemini"}}"#, label("Gemini")),
            (r#"{"model":{"id":"gemini-x"}}"#, label("gemini-x")),
            (
                r#"{"model":{"display_name":"","id":"gemini-x"}}"#,
                label("gemini-x"),
            ),
            (r#"{"model":{"display_name":"","id":""}}"#, None),
            (
                r#"{"model":{"display_name":7,"id":"gemini-x"}}"#,
                label("gemini-x"),
            ),
            (
                r#"{"model":{"display_name":"Gemini","id":"gemini-x","effort":"medium"}}"#,
                label("Gemini"),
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
            // Before a model is selected: zero tokens, window "unknown".
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":0}}"#,
                ctx(Some(0), None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":0,"context_window_size":1048576}}"#,
                ctx(Some(0), Some(1_048_576)),
            ),
            (
                r#"{"context_window":{"context_window_size":0}}"#,
                ctx(None, None),
            ),
            (
                r#"{"context_window":{"total_input_tokens":15194,"context_window_size":1048576,"used_percentage":2.97}}"#,
                ctx(Some(15_194), Some(1_048_576)),
            ),
            (
                r#"{"context_window":{"total_input_tokens":15194.0,"context_window_size":1048576.0}}"#,
                ctx(Some(15_194), Some(1_048_576)),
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
                r#"{"context_window":{"total_input_tokens":1e30,"context_window_size":-0.0}}"#,
                ctx(None, None),
            ),
        ];
        for (json, expected) in cases {
            assert_eq!(session(json).context, expected, "{json}");
        }
    }

    #[test]
    fn cache_is_never_reported() {
        let cases = [
            "{}",
            r#"{"context_window":{"current_usage":null}}"#,
            r#"{"context_window":{"current_usage":{"cache_read_input_tokens":0}}}"#,
            r#"{"context_window":{"current_usage":{"cache_read_input_tokens":8497,"cache_creation_input_tokens":3}}}"#,
            r#"{"prompt_cache":{"warm":true,"expires_at":100}}"#,
        ];
        for json in cases {
            assert_eq!(session(json).cache, CacheState::NotApplicable, "{json}");
        }
    }

    #[test]
    fn empty_object_has_unknown_model_and_context() {
        assert_eq!(
            session("{}"),
            Session {
                cache: CacheState::NotApplicable,
                ..Session::default()
            }
        );
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json = r#"{"future":{"a":1},"model":{"display_name":"Gemini","extra":[1]},"email":"x@example.com","version":"9"}"#;
        assert_eq!(session(json).model, Some(String::from("Gemini")));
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
