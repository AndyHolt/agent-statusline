//! Deserialisation helpers shared by the input adapters.
//!
//! Payloads are untrusted, so a value of the wrong type becomes unknown
//! (`None`) instead of failing the whole parse.

use num_traits::ToPrimitive;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Deserialises a field, mapping a value of the wrong type to `None`.
pub(super) fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).ok())
}

/// Deserialises a non-negative whole number, mapping anything else to `None`.
pub(super) fn lenient_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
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

/// Treats an empty string as unknown.
pub(super) fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.is_empty())
}
