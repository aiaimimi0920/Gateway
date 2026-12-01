//! Single-pass streaming JSON probe for SSE model declarations without DOM allocation.
use std::borrow::Cow;
use std::fmt;

use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;

#[derive(Default)]
pub(super) enum ModelField<'de> {
    #[default]
    Absent,
    Invalid,
    Str(Cow<'de, str>),
}

#[derive(Default)]
pub(super) struct EnvelopeProbe<'de> {
    pub(super) choices_is_array: bool,
    pub(super) model: ModelField<'de>,
    pub(super) event_type: Option<Cow<'de, str>>,
    pub(super) message_model: ModelField<'de>,
    pub(super) response_model: ModelField<'de>,
}

struct CowStrVisitor;

impl<'de> Visitor<'de> for CowStrVisitor {
    type Value = Cow<'de, str>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON string")
    }

    fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> {
        Ok(Cow::Borrowed(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(Cow::Owned(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
        Ok(Cow::Owned(v))
    }
}

struct OptionalCowStr<'de>(Option<Cow<'de, str>>);

impl<'de> Deserialize<'de> for OptionalCowStr<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OptVisitor;
        impl<'de> Visitor<'de> for OptVisitor {
            type Value = OptionalCowStr<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(Some(Cow::Borrowed(v))))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(Some(Cow::Owned(v.to_owned()))))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(Some(Cow::Owned(v))))
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(OptionalCowStr(None))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(OptionalCowStr(None))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(OptionalCowStr(None))
            }
        }
        deserializer.deserialize_any(OptVisitor)
    }
}

impl<'de> Deserialize<'de> for ModelField<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = OptionalCowStr::deserialize(deserializer)?;
        Ok(match value.0 {
            Some(s) => ModelField::Str(s),
            None => ModelField::Invalid,
        })
    }
}

struct IsArray(bool);

impl<'de> Deserialize<'de> for IsArray {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ArrayVisitor;
        impl<'de> Visitor<'de> for ArrayVisitor {
            type Value = IsArray;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(IsArray(false))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(IsArray(true))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(IsArray(false))
            }
        }
        deserializer.deserialize_any(ArrayVisitor)
    }
}

struct NestedModel<'de>(ModelField<'de>);

impl<'de> Deserialize<'de> for NestedModel<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct NestedVisitor;
        impl<'de> Visitor<'de> for NestedVisitor {
            type Value = NestedModel<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(NestedModel(ModelField::Absent))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut model = ModelField::Absent;
                while let Some(key) = map.next_key_seed(KeySeed)? {
                    if key.as_ref() == "model" {
                        model = map.next_value::<ModelField<'de>>()?;
                    } else {
                        let _ = map.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(NestedModel(model))
            }
        }
        deserializer.deserialize_any(NestedVisitor)
    }
}

struct KeySeed;

impl<'de> serde::de::DeserializeSeed<'de> for KeySeed {
    type Value = Cow<'de, str>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_str(CowStrVisitor)
    }
}

impl<'de> Deserialize<'de> for EnvelopeProbe<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EnvelopeVisitor;
        impl<'de> Visitor<'de> for EnvelopeVisitor {
            type Value = EnvelopeProbe<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any JSON value")
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(EnvelopeProbe::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(EnvelopeProbe::default())
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut probe = EnvelopeProbe::default();
                while let Some(key) = map.next_key_seed(KeySeed)? {
                    match key.as_ref() {
                        "choices" => probe.choices_is_array = map.next_value::<IsArray>()?.0,
                        "model" => probe.model = map.next_value::<ModelField<'de>>()?,
                        "type" => probe.event_type = map.next_value::<OptionalCowStr<'de>>()?.0,
                        "message" => probe.message_model = map.next_value::<NestedModel<'de>>()?.0,
                        "response" => {
                            probe.response_model = map.next_value::<NestedModel<'de>>()?.0;
                        }
                        _ => {
                            let _ = map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(probe)
            }
        }
        deserializer.deserialize_any(EnvelopeVisitor)
    }
}
