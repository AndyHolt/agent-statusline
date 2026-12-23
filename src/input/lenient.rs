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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn non_negative_integer_cases() {
        let cases: [(&str, Value, Option<u64>); 17] = [
            ("zero", json!(0), Some(0)),
            ("integer", json!(15_500), Some(15_500)),
            ("u64 max", json!(u64::MAX), Some(u64::MAX)),
            ("integral float", json!(5.0), Some(5)),
            ("exponent float", json!(2e5), Some(200_000)),
            ("negative zero", json!(-0.0), Some(0)),
            ("negative integer", json!(-1), None),
            ("negative float", json!(-0.5), None),
            ("negative integral float", json!(-2.0), None),
            ("fraction", json!(1.5), None),
            ("float beyond u64", json!(1.844_674_407_370_955_2e19), None),
            ("string", json!("5"), None),
            ("null", Value::Null, None),
            ("bool", json!(true), None),
            ("array", json!([1]), None),
            ("object", json!({"n": 1}), None),
            ("i64 min", json!(i64::MIN), None),
        ];
        for (name, value, expected) in cases {
            assert_eq!(non_negative_integer(&value), expected, "{name}");
        }
    }

    #[test]
    fn lenient_u64_maps_bad_values_to_none() {
        assert_eq!(lenient_u64(json!(7)).unwrap(), Some(7));
        assert_eq!(lenient_u64(json!(7.0)).unwrap(), Some(7));
        assert_eq!(lenient_u64(json!(-7)).unwrap(), None);
        assert_eq!(lenient_u64(json!("7")).unwrap(), None);
        assert_eq!(lenient_u64(Value::Null).unwrap(), None);
    }

    #[test]
    fn lenient_maps_wrong_type_to_none() {
        assert_eq!(lenient::<_, String>(json!("x")).unwrap(), Some("x".into()));
        assert_eq!(lenient::<_, String>(json!(1)).unwrap(), None);
        assert_eq!(lenient::<_, String>(Value::Null).unwrap(), None);
        assert_eq!(lenient::<_, bool>(json!("true")).unwrap(), None);
        assert_eq!(lenient::<_, bool>(json!(false)).unwrap(), Some(false));
    }

    #[test]
    fn non_empty_treats_empty_string_as_unknown() {
        assert_eq!(non_empty(None), None);
        assert_eq!(non_empty(Some(String::new())), None);
        assert_eq!(non_empty(Some("x".into())), Some("x".into()));
        // Whitespace is a value, not emptiness.
        assert_eq!(non_empty(Some(" ".into())), Some(" ".into()));
    }
}
