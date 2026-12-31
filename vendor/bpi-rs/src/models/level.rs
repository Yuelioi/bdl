use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// 等级信息
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct LevelInfo {
    /// 当前等级 0-6
    pub current_level: i32,
    pub current_min: i32,
    pub current_exp: i32,
    /// 下一等级所需经验，满级时为 `"--"`。
    pub next_exp: NextExp,
}

/// 下一等级经验。仅接受 i32 范围内的整数和满级标记 `"--"`。
#[derive(Debug, Clone, Default)]
pub enum NextExp {
    Value(i32),
    #[default]
    Infinite,
}

impl Serialize for NextExp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Value(value) => serializer.serialize_i32(*value),
            Self::Infinite => serializer.serialize_str("--"),
        }
    }
}

impl<'de> Deserialize<'de> for NextExp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::String(s) if s == "--" => Ok(Self::Infinite),
            value => i32::deserialize(value)
                .map(Self::Value)
                .map_err(|_| serde::de::Error::custom("next_exp 必须为 i32 整数或满级标记 --")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn next_exp_preserves_integer_boundaries_and_max_level() -> serde_json::Result<()> {
        for v in [i32::MIN, 0, 1, i32::MAX] {
            let exp: NextExp = serde_json::from_value(json!(v))?;
            assert!(matches!(exp, NextExp::Value(value) if value == v));
            assert_eq!(serde_json::to_value(exp)?, v);
        }
        let infinite: NextExp = serde_json::from_value(json!("--"))?;
        assert!(matches!(infinite, NextExp::Infinite));
        assert_eq!(serde_json::to_value(infinite)?, "--");
        Ok(())
    }

    #[test]
    fn next_exp_rejects_invalid_values_instead_of_truncating_or_defaulting() {
        for v in [
            json!(i64::from(i32::MAX) + 1),
            json!(i64::from(i32::MIN) - 1),
            json!(u64::MAX),
            json!(1.25),
            json!("100"),
            json!("unknown"),
            json!(null),
            json!(false),
            json!({}),
        ] {
            assert!(serde_json::from_value::<NextExp>(v).is_err());
        }
    }
}
