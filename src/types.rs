//! The JTD shapes this crate produces: the full form ([`Jtd`]) and the
//! minified form ([`JtdMin`]), with their type keywords.
//!
//! These mirror `IJtd`/`IJtdMin` from `@azerothian/jtd-types`. Field order
//! in each struct is the order the keys are written in.

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::fmt;

/// A dictionary of named full-form definitions, in insertion order.
pub type JtdDict = IndexMap<String, Jtd>;

/// A dictionary of named minified definitions, in insertion order.
pub type JtdMinDict = IndexMap<String, JtdMin>;

macro_rules! type_keyword {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal,)* }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant,)*
            /// Any other keyword, written as-is.
            Custom(String),
        }

        impl $name {
            /// The keyword as written in JSON.
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)*
                    Self::Custom(s) => s,
                }
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                match s {
                    $($text => Self::$variant,)*
                    other => Self::Custom(other.to_owned()),
                }
            }
        }

        impl From<String> for $name {
            fn from(s: String) -> Self {
                match Self::from(s.as_str()) {
                    Self::Custom(_) => Self::Custom(s),
                    known => known,
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d).map(Self::from)
            }
        }
    };
}

type_keyword! {
    /// JTD type keywords (`JtdType`), plus `unknown` for scalars with no mapping.
    JtdType {
        /// `boolean`
        Boolean => "boolean",
        /// `string`
        String => "string",
        /// `timestamp`: an RFC 3339 timestamp string.
        Timestamp => "timestamp",
        /// `float32`
        Float32 => "float32",
        /// `float64`
        Float64 => "float64",
        /// `int8`
        Int8 => "int8",
        /// `uint8`
        Uint8 => "uint8",
        /// `int16`
        Int16 => "int16",
        /// `uint16`
        Uint16 => "uint16",
        /// `int32`
        Int32 => "int32",
        /// `uint32`
        Uint32 => "uint32",
        /// `unknown`: a custom scalar the resolver didn't map, or (for a schema
        /// that was not validated) a type the schema doesn't define.
        Unknown => "unknown",
    }
}

type_keyword! {
    /// Minified type keywords (`JtdMinType`).
    JtdMinType {
        /// `b` (boolean)
        Boolean => "b",
        /// `st` (string)
        String => "st",
        /// `tz` (timestamp)
        Timestamp => "tz",
        /// `f32`
        Float32 => "f32",
        /// `f64`
        Float64 => "f64",
        /// `i8`
        Int8 => "i8",
        /// `ui8`
        Uint8 => "ui8",
        /// `i16`
        Int16 => "i16",
        /// `ui16`
        Uint16 => "ui16",
        /// `i32`
        Int32 => "i32",
        /// `ui32`
        Uint32 => "ui32",
        /// `u` (unknown)
        Unknown => "u",
    }
}

/// Metadata on a full-form definition.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JtdMetadata {
    /// The GraphQL type name, on object, input object, interface, union and
    /// enum definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `true` on the query, mutation and subscription root types.
    #[serde(
        rename = "rootElement",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub root_element: Option<bool>,
    /// `true` on the innermost level of a field or argument of the GraphQL
    /// `ID` scalar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<bool>,
    /// `true` on interface definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<bool>,
    /// `true` on union definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub union: Option<bool>,
    /// On interface definitions: the object types that implement it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementations: Option<Vec<String>>,
    /// Anything else, for example keys added by a scalar post-processor.
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

/// A full-form definition (`IJtd`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Jtd {
    /// `type`
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<JtdType>,
    /// `ref`: the name of another definition.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub ref_: Option<String>,
    /// `elements`: the item definition of a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elements: Option<Box<Jtd>>,
    /// `metadata`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<JtdMetadata>,
    /// `enum`: the values of an enum.
    #[serde(rename = "enum", default, skip_serializing_if = "Option::is_none")]
    pub enum_: Option<Vec<String>>,
    /// `properties`: required (non-null) fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<JtdDict>,
    /// `optionalProperties`: nullable fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional_properties: Option<JtdDict>,
    /// `nullable`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nullable: Option<bool>,
    /// `values`: the value definition of a map. GraphQL has no map type, so
    /// the generator never writes it; it is kept so documents written by
    /// other tools against `IJtd` (de)serialise without loss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Box<Jtd>>,
    /// `discriminator`: `__typename` on union definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discriminator: Option<String>,
    /// `mapping`: a union's member types, each as a `ref`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<JtdDict>,
    /// `arguments`: a field's GraphQL arguments (not part of RFC 8927).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<JtdDict>,
}

/// The root metadata: the names of the root operation types.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RootMetadata {
    /// Name of the mutation root type, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation: Option<String>,
    /// Name of the query root type, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Name of the subscription root type, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<String>,
    /// Anything else. The schema generators leave it empty; callers of
    /// `generate_jtd_from_types` / `generate_jtd_min_from_types` can put
    /// their own root metadata here.
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

/// The generated full-form document (`IJtdRoot`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JtdRoot {
    /// Root type names.
    pub metadata: RootMetadata,
    /// Every non-root object, input object, interface, union and enum, by
    /// name.
    pub definitions: JtdDict,
    /// The root types (query, mutation, subscription), by name.
    pub optional_properties: JtdDict,
}

/// Metadata on a minified definition.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JtdMinMetadata {
    /// `n`: the GraphQL type name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<String>,
    /// `re`: `true` on root types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re: Option<bool>,
    /// `id`: `true` on fields of the GraphQL `ID` scalar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<bool>,
    /// `if`: `true` on interface definitions.
    #[serde(rename = "if", default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<bool>,
    /// `un`: `true` on union definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub un: Option<bool>,
    /// `im`: on interface definitions, the object types that implement it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub im: Option<Vec<String>>,
    /// Anything else, for example keys added by a scalar post-processor.
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

/// A minified definition (`IJtdMin`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JtdMin {
    /// `t`: type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<JtdMinType>,
    /// `ref`
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub ref_: Option<String>,
    /// `el`: list elements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub el: Option<Box<JtdMin>>,
    /// `md`: metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md: Option<JtdMinMetadata>,
    /// `em`: enum values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub em: Option<Vec<String>>,
    /// `p`: properties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<JtdMinDict>,
    /// `rq`: `true` when non-null (the opposite of `nullable`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rq: Option<bool>,
    /// `v`: values (a map's value definition). Never written by the
    /// generator (GraphQL has no map type); kept for `IJtdMin` parity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<Box<JtdMin>>,
    /// `d`: discriminator (`__typename` on union definitions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<String>,
    /// `mp`: mapping (a union's member types, each as a `ref`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mp: Option<JtdMinDict>,
    /// `args`: a field's GraphQL arguments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<JtdMinDict>,
}

/// The generated minified document (`IJtdMinRoot`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct JtdMinRoot {
    /// `md`: root type names.
    pub md: RootMetadata,
    /// `def`: every non-root object, input object, interface, union and
    /// enum, by name.
    pub def: JtdMinDict,
    /// `p`: the root types, by name.
    pub p: JtdMinDict,
}
