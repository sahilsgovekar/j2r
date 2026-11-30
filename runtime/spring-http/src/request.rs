use serde::Deserialize;
use serde::de::{DeserializeSeed, Error, IgnoredAny, MapAccess, Visitor};
use std::fmt;

pub(crate) fn decode(bytes: &[u8], components: &[&str]) -> Result<Vec<i32>, serde_json::Error> {
    // Jackson reads a single root value with FAIL_ON_TRAILING_TOKENS disabled.
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    RequestRecord { components }.deserialize(&mut deserializer)
}

struct RequestRecord<'a> {
    components: &'a [&'a str],
}

impl<'de> DeserializeSeed<'de> for RequestRecord<'_> {
    type Value = Vec<i32>;

    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for RequestRecord<'_> {
    type Value = Vec<i32>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON object for the request record")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = vec![0; self.components.len()];
        while let Some(key) = map.next_key::<String>()? {
            if let Some(index) = self
                .components
                .iter()
                .position(|component| *component == key)
            {
                // Decode every occurrence so an invalid earlier duplicate also fails.
                values[index] = map.next_value::<JavaInt>()?.0;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(values)
    }
}

pub(crate) struct JavaInt(pub(crate) i32);

impl<'de> Deserialize<'de> for JavaInt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(IntVisitor)
    }
}

struct IntVisitor;

impl<'de> Visitor<'de> for IntVisitor {
    type Value = JavaInt;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a Jackson-compatible Java int")
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(JavaInt(0))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
        i32::try_from(value).map(JavaInt).map_err(E::custom)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        i32::try_from(value).map(JavaInt).map_err(E::custom)
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
        if !value.is_finite() || value < i32::MIN as f64 || value > i32::MAX as f64 {
            return Err(E::custom("floating-point value exceeds Java int bounds"));
        }
        Ok(JavaInt(value as i32))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        let value = value.trim_matches(|character| character <= '\u{20}');
        if value.is_empty() || value == "null" {
            return Ok(JavaInt(0));
        }
        value.parse::<i32>().map(JavaInt).map_err(E::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn applies_jackson_defaults_coercion_and_duplicate_order() {
        let fields = ["id", "subtotal", "fee"];
        for (json, expected) in [
            ("{}", vec![0, 0, 0]),
            (
                r#"{"id":null,"subtotal":" 12 ","fee":-2.9}"#,
                vec![0, 12, -2],
            ),
            (
                r#"{"subtotal":1,"subtotal":2,"unknown":[true,{}]}"#,
                vec![0, 2, 0],
            ),
            (r#"{"id":4} trailing"#, vec![4, 0, 0]),
        ] {
            assert_eq!(decode(json.as_bytes(), &fields).unwrap(), expected);
        }
    }

    #[test]
    fn rejects_invalid_values_before_they_can_be_overwritten() {
        for json in [
            r#"{"id":true,"id":4}"#,
            r#"{"id":2147483648}"#,
            r#"{"id":2147483647.5}"#,
            r#"{"id":"1.0"}"#,
            r#"{"id":[]}"#,
            r#"{"id":{}}"#,
            r#"{"id":"x"}"#,
            r#"{"id":"0x10"}"#,
            r#"{"id":"1 2"}"#,
            r#"{"id":"#,
            "null",
            "[]",
            "",
        ] {
            assert!(decode(json.as_bytes(), &["id"]).is_err(), "{json}");
        }
    }
}
