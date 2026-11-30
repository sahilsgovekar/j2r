use serde::{
    Serialize, Serializer,
    de::{DeserializeSeed, Error, IgnoredAny, MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt::{self, Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaString(Vec<u16>);

impl JavaString {
    pub fn from_units(units: Vec<u16>) -> Self {
        Self(units)
    }

    pub fn not_blank(&self) -> bool {
        // Hibernate Validator 8.0.3 uses String.trim(), whose cutoff is U+0020.
        self.0.iter().any(|unit| *unit > 0x20)
    }

    pub fn size_between(&self, min: u32, max: u32) -> bool {
        let length = self.0.len();
        length >= min as usize && length <= max as usize
    }

    fn from_json_token(token: &str) -> Result<Self, &'static str> {
        let content = token
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .ok_or("expected a JSON String token")?;
        let mut chars = content.chars();
        let mut units = Vec::new();
        while let Some(character) = chars.next() {
            if character == '\\' {
                let escaped = chars.next().ok_or("incomplete JSON escape")?;
                match escaped {
                    '"' => units.push(b'"' as u16),
                    '\\' => units.push(b'\\' as u16),
                    '/' => units.push(b'/' as u16),
                    'b' => units.push(8),
                    'f' => units.push(12),
                    'n' => units.push(10),
                    'r' => units.push(13),
                    't' => units.push(9),
                    'u' => {
                        let mut unit = 0u16;
                        for _ in 0..4 {
                            let digit = chars
                                .next()
                                .and_then(|value| value.to_digit(16))
                                .ok_or("invalid UTF-16 JSON escape")?;
                            unit = (unit << 4) | digit as u16;
                        }
                        units.push(unit);
                    }
                    _ => return Err("unsupported JSON escape"),
                }
            } else {
                let mut encoded = [0; 2];
                units.extend_from_slice(character.encode_utf16(&mut encoded));
            }
        }
        Ok(Self(units))
    }
}

impl Serialize for JavaString {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut json = String::from("\"");
        for unit in &self.0 {
            if (0x20..=0x7e).contains(unit) && !matches!(*unit, 0x22 | 0x5c) {
                json.push(char::from_u32(*unit as u32).unwrap());
            } else {
                write!(&mut json, "\\u{unit:04X}").expect("writing to an in-memory String");
            }
        }
        json.push('"');
        let raw = RawValue::from_string(json).map_err(serde::ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

#[derive(Clone, Copy)]
pub enum FieldKind {
    Int,
    String,
}

pub struct Field {
    pub name: &'static str,
    pub kind: FieldKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Int(i32),
    String(Option<JavaString>),
}

impl Value {
    pub fn as_int(&self) -> i32 {
        match self {
            Self::Int(value) => *value,
            _ => unreachable!("compiler-validated int DTO component"),
        }
    }

    pub fn as_string(&self) -> &Option<JavaString> {
        match self {
            Self::String(value) => value,
            _ => unreachable!("compiler-validated String DTO component"),
        }
    }
}

pub(crate) fn decode(bytes: &[u8], fields: &[Field]) -> Result<Vec<Value>, serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    TypedRecord { fields }.deserialize(&mut deserializer)
}

struct TypedRecord<'a> {
    fields: &'a [Field],
}

impl<'de> DeserializeSeed<'de> for TypedRecord<'_> {
    type Value = Vec<Value>;

    fn deserialize<D: serde::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for TypedRecord<'_> {
    type Value = Vec<Value>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a typed JSON request record")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = self
            .fields
            .iter()
            .map(|field| match field.kind {
                FieldKind::Int => Value::Int(0),
                FieldKind::String => Value::String(None),
            })
            .collect::<Vec<_>>();
        while let Some(key) = map.next_key::<String>()? {
            if let Some(index) = self.fields.iter().position(|field| field.name == key) {
                values[index] = match self.fields[index].kind {
                    FieldKind::Int => Value::Int(map.next_value::<crate::request::JavaInt>()?.0),
                    FieldKind::String => {
                        let raw = map.next_value::<Box<RawValue>>()?;
                        let token = raw.get();
                        let value = if token == "null" {
                            None
                        } else if token.starts_with('"') {
                            Some(JavaString::from_json_token(token).map_err(A::Error::custom)?)
                        } else if token.starts_with(['{', '[']) {
                            return Err(A::Error::custom(
                                "structured JSON value cannot bind to String",
                            ));
                        } else {
                            // Jackson preserves numeric token spelling when coercing to String.
                            Some(JavaString::from_units(token.encode_utf16().collect()))
                        };
                        Value::String(value)
                    }
                };
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_utf16_nulls_and_scalar_spelling() {
        let fields = [Field {
            name: "name",
            kind: FieldKind::String,
        }];
        for (json, expected) in [
            ("{}", None),
            (r#"{"name":null}"#, None),
            (r#"{"name":1e+03}"#, Some(vec![49, 101, 43, 48, 51])),
            (r#"{"name":"\uD800"}"#, Some(vec![0xd800])),
            (r#"{"name":"\uD83D\uDE00"}"#, Some(vec![0xd83d, 0xde00])),
        ] {
            assert_eq!(
                decode(json.as_bytes(), &fields).unwrap(),
                vec![Value::String(expected.map(JavaString::from_units))]
            );
        }
        assert!(decode(br#"{"name":[]}"#, &fields).is_err());
        assert!(decode(br#"{"name":{},"name":"ok"}"#, &fields).is_err());
    }

    #[test]
    fn applies_pinned_notblank_and_utf16_size_semantics() {
        assert!(!JavaString::from_units(vec![0, 9, 32]).not_blank());
        assert!(JavaString::from_units(vec![0x2003]).not_blank());
        let emoji = JavaString::from_units(vec![0xd83d, 0xde00]);
        assert!(!emoji.size_between(0, 1));
        assert!(emoji.size_between(2, 2));
        assert_eq!(serde_json::to_string(&emoji).unwrap(), r#""\uD83D\uDE00""#);
        let lone = JavaString::from_units(vec![0xd800]);
        assert_eq!(serde_json::to_string(&Some(lone)).unwrap(), r#""\uD800""#);
        assert_eq!(
            serde_json::to_string(&Option::<JavaString>::None).unwrap(),
            "null"
        );
    }
}
