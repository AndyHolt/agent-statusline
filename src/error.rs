//! Library error type.

/// Failure to turn agent input into a session.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The input was not valid JSON.
    #[error("input is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The input was valid JSON but not an object.
    #[error("input is not a JSON object")]
    NotAnObject,
}
