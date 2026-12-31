use serde::{Deserialize, Deserializer, de};

pub(crate) fn deserialize_u64_from_string_or_number<'de, D>(
    deserializer: D,
) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;

    match value {
        serde_json::Value::Number(number) => number
            .as_u64()
            .ok_or_else(|| de::Error::custom("value must be a non-negative integer")),
        serde_json::Value::String(text) => text
            .parse::<u64>()
            .map_err(|_| de::Error::custom("value must be a numeric string")),
        _ => Err(de::Error::custom("value must be a string or number")),
    }
}

pub(crate) fn optional_u64_from_string_or_number<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(transparent)]
    struct Id(#[serde(deserialize_with = "deserialize_u64_from_string_or_number")] u64);
    Ok(Option::<Id>::deserialize(d)?.map(|id| id.0))
}

/// 服务以 null 表示已没有条目的列表。缺字段和损坏的条目仍然报错。
#[cfg(any(feature = "video", feature = "creativecenter"))]
pub(crate) fn list_or_null<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    Ok(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Fixture {
        #[serde(deserialize_with = "deserialize_u64_from_string_or_number")]
        value: u64,
    }

    #[test]
    fn mixed_id_encoding_is_strict_about_range_and_shape() {
        for value in [
            serde_json::json!(u64::MAX),
            serde_json::json!(u64::MAX.to_string()),
        ] {
            let id = serde_json::from_value::<Fixture>(serde_json::json!({"value":value})).unwrap();
            assert_eq!(id.value, u64::MAX);
        }
        for value in ["-1", r#""-1""#, "null", "0.5", r#""18446744073709551616""#] {
            assert!(serde_json::from_str::<Fixture>(&format!(r#"{{"value":{value}}}"#)).is_err());
        }
    }

    #[test]
    fn deserializes_number() {
        let fixture: Fixture = serde_json::from_str(r#"{ "value": 42 }"#).unwrap();

        assert_eq!(fixture.value, 42);
    }

    #[test]
    fn deserializes_numeric_string() {
        let fixture: Fixture = serde_json::from_str(r#"{ "value": "42" }"#).unwrap();

        assert_eq!(fixture.value, 42);
    }
}
