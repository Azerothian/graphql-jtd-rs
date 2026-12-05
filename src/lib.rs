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
//! Errors the TypeScript library logs through `debug` are logged here with
//! [`tracing`] at error level, target `graphql_jtd`.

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

/// The SDL could not be parsed or built into a schema.
#[derive(Debug, Clone)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// Parses SDL into a schema. Like graphql-js `buildSchema`, a schema with
/// no query type is accepted.
pub fn parse_schema(sdl: &str) -> Result<Schema, Error> {
    Schema::parse(sdl, "schema.graphql").map_err(|e| Error(e.errors.to_string()))
}

/// Parses SDL and generates the full-form document.
pub fn generate_jtd_from_sdl(sdl: &str, options: &JtdOptions<'_>) -> Result<JtdRoot, Error> {
    Ok(generate_jtd_from_schema(&parse_schema(sdl)?, options))
}

/// Parses SDL and generates the minified document.
pub fn generate_jtd_min_from_sdl(
    sdl: &str,
    options: &JtdMinOptions<'_>,
) -> Result<JtdMinRoot, Error> {
    Ok(generate_jtd_min_from_schema(&parse_schema(sdl)?, options))
}
