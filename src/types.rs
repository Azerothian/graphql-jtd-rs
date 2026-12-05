//! The JTD shapes this crate produces: the full form ([`Jtd`]) and the
//! minified form ([`JtdMin`]), with their type keywords.
//!
//! These mirror `IJtd`/`IJtdMin` from `@azerothian/jtd-types`. Field order
//! in each struct is the order the keys are written in, chosen so the JSON
//! matches the TypeScript library's output key for key.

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
        /// `unknown`: a custom scalar the resolver didn't map.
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
    /// The GraphQL type name, on object, input object and enum definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `true` on the query, mutation and subscription root types.
    #[serde(
        rename = "rootElement",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub root_element: Option<bool>,
    /// `true` on fields of the GraphQL `ID` scalar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<bool>,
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
    /// `values`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Box<Jtd>>,
    /// `discriminator`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discriminator: Option<String>,
    /// `mapping`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<JtdDict>,
    /// `arguments`: a field's GraphQL arguments (not part of RFC 8927).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<JtdDict>,
}

/// The root metadata: the names of the query and mutation root types.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RootMetadata {
    /// Name of the mutation root type, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation: Option<String>,
    /// Name of the query root type, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: IndexMap<String, Value>,
}

/// The generated full-form document (`IJtdRoot`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JtdRoot {
    /// Root type names.
    pub metadata: RootMetadata,
    /// Every non-root object, input object and enum, by name.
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
    /// `enum`: enum values. (The TypeScript types call this `em`, but the
    /// generator writes `enum`; this crate writes `enum` too.)
    #[serde(rename = "enum", default, skip_serializing_if = "Option::is_none")]
    pub enum_: Option<Vec<String>>,
    /// `em`: enum values, as named in the TypeScript types. Never written by
    /// the generator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub em: Option<Vec<String>>,
    /// `p`: properties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<JtdMinDict>,
    /// `rq`: `true` when non-null (the opposite of `nullable`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rq: Option<bool>,
    /// `v`: values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<Box<JtdMin>>,
    /// `d`: discriminator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<String>,
    /// `mp`: mapping.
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
    /// `def`: every non-root object, input object and enum, by name.
    pub def: JtdMinDict,
    /// `p`: the root types, by name.
    pub p: JtdMinDict,
}
