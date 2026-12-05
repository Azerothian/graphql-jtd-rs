//! Generate [JSON Type Definition](https://www.rfc-editor.org/rfc/rfc8927)
//! style documents from a GraphQL schema, in a full form and a minified
//! form. A Rust port of
//! [`@azerothian/graphql-jtd`](https://github.com/Azerothian/graphql-jtd)
//! 4.x: for the same schema and options it produces the same JSON.
//!
//! ```
//! use graphql_jtd::{generate_jtd_from_sdl, JtdOptions, JtdType};
//!
//! let sdl = "scalar Date type Query { hello: String! when: Date }";
//! let options = JtdOptions::new().custom_scalar_resolver(|_field, ty, _obj| {
//!     (ty.inner_named_type() == "Date").then_some(JtdType::Timestamp)
//! });
//! let root = generate_jtd_from_sdl(sdl, &options).unwrap();
//!
//! let query = &root.optional_properties["Query"];
//! assert_eq!(query.properties.as_ref().unwrap()["hello"].type_, Some(JtdType::String));
//! assert_eq!(
//!     serde_json::to_string(&query.optional_properties.as_ref().unwrap()["when"]).unwrap(),
//!     r#"{"type":"timestamp","nullable":true}"#,
//! );
//! ```
//!
//! # Mapping
//!
//! - `Int` → `int32`, `Float` → `float32`, `String` → `string`,
//!   `Boolean` → `boolean`, `ID` → `string` with `metadata.id = true`.
//! - Other scalars go through the custom scalar resolver, else `unknown`.
//! - Objects, input objects, interfaces, unions and enums become `ref`s to
//!   their definitions.
//! - Every list level becomes `elements` (`el`), and every level, items
//!   included, says whether it is nullable (`nullable` / `rq`).
//! - Interfaces are defined like objects, with `metadata.interface` and
//!   `metadata.implementations`. Unions are defined with
//!   `discriminator: "__typename"` and a `mapping` of `ref`s to their
//!   members.
//! - Root types go in `optionalProperties` (`p`), everything else in
//!   `definitions` (`def`).
//!
//! SDL is validated before mapping ([`validate_schema`]); an invalid schema
//! is an [`Error`]. Problems the TypeScript library logs through `debug`
//! (a custom scalar with no mapping) are logged here with [`tracing`] at
//! error level, target `graphql_jtd`.

mod context;
pub mod full;
pub mod min;
mod types;

pub use apollo_compiler;
pub use context::{CurrentObject, CustomScalarResolver, ObjectKind, Options, ScalarPostProcessor};
pub use full::{generate_jtd_from_schema, generate_jtd_from_types};
pub use min::{generate_jtd_min_from_schema, generate_jtd_min_from_types};
pub use types::*;

use apollo_compiler::Schema;

/// Options for the full form.
pub type JtdOptions<'a> = Options<'a, Jtd, JtdType>;

/// Options for the minified form.
pub type JtdMinOptions<'a> = Options<'a, JtdMin, JtdMinType>;

/// Why a document could not be generated.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The SDL could not be parsed or built into a schema (syntax errors,
    /// two definitions of the same type, ...). The message is
    /// apollo-compiler's diagnostics, with source locations.
    Parse(String),
    /// The SDL was built into a schema, but the schema is not valid GraphQL
    /// (an undefined type, an object type with no fields, an input type used
    /// as an output, ...). The message is apollo-compiler's diagnostics, with
    /// source locations.
    Invalid(String),
    /// Two definitions passed to `generate_jtd_from_types` /
    /// `generate_jtd_min_from_types` have the same name, so one would
    /// overwrite the other.
    DuplicateName {
        /// The name.
        name: String,
        /// The positions of the two definitions in the list.
        indices: (usize, usize),
    },
    /// A definition passed to `generate_jtd_from_types` /
    /// `generate_jtd_min_from_types` has no `metadata.name` / `md.n`, so it
    /// has no key in the document.
    Unnamed {
        /// Its position in the list.
        index: usize,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                write!(f, "cannot parse the GraphQL schema:\n{diagnostics}")
            }
            Self::Invalid(diagnostics) => write!(f, "invalid GraphQL schema:\n{diagnostics}"),
            Self::DuplicateName { name, indices } => write!(
                f,
                "duplicate definition name `{name}` (definitions {} and {})",
                indices.0, indices.1
            ),
            Self::Unnamed { index } => write!(f, "definition {index} has no name"),
        }
    }
}

impl std::error::Error for Error {}

/// Parses SDL into a schema and validates it with [`validate_schema`].
pub fn parse_schema(sdl: &str) -> Result<Schema, Error> {
    let schema =
        Schema::parse(sdl, "schema.graphql").map_err(|e| Error::Parse(e.errors.to_string()))?;
    validate_schema(&schema)?;
    Ok(schema)
}

/// Checks that a schema is valid GraphQL, with one exception: like graphql-js
/// `buildSchema`, a schema with no query type is accepted (it has no query
/// root, and `metadata.query` is left out).
///
/// [`parse_schema`] and the `*_from_sdl` generators call this. The
/// generators that take a [`Schema`] do not, so call it first for a schema
/// built some other way.
pub fn validate_schema(schema: &Schema) -> Result<(), Error> {
    let Err(invalid) = schema.clone().validate() else {
        return Ok(());
    };
    let message: String = invalid
        .errors
        .iter()
        .filter(|d| d.error.unstable_error_name() != Some("QueryRootOperationType"))
        .map(|d| d.to_string())
        .collect();
    if message.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(message))
    }
}

/// Parses and validates SDL, and generates the full-form document.
pub fn generate_jtd_from_sdl(sdl: &str, options: &JtdOptions<'_>) -> Result<JtdRoot, Error> {
    Ok(generate_jtd_from_schema(&parse_schema(sdl)?, options))
}

/// Parses and validates SDL, and generates the minified document.
pub fn generate_jtd_min_from_sdl(
    sdl: &str,
    options: &JtdMinOptions<'_>,
) -> Result<JtdMinRoot, Error> {
    Ok(generate_jtd_min_from_schema(&parse_schema(sdl)?, options))
}

/// Checks the names of definitions passed to `generate_*_from_types`: every
/// one has a name, and no two share one (roots included).
pub(crate) fn check_names<'a>(
    names: impl IntoIterator<Item = Option<&'a str>>,
) -> Result<(), Error> {
    let mut seen = std::collections::HashMap::new();
    for (index, name) in names.into_iter().enumerate() {
        let name = name.ok_or(Error::Unnamed { index })?;
        if let Some(first) = seen.insert(name, index) {
            return Err(Error::DuplicateName {
                name: name.to_owned(),
                indices: (first, index),
            });
        }
    }
    Ok(())
}
