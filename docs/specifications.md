# graphql-jtd specification

This document describes how graphql-jtd **behaves today**: its input model,
the two output forms it writes, its public API and its guarantees. The
overview and quick start are in the [README](../README.md). If this document
and the code disagree, the tests under `tests/` and the golden fixtures under
`tests/fixtures/` decide.

- **Reference implementation:** [`@azerothian/graphql-jtd`](https://github.com/Azerothian/graphql-jtd)
  4.0.0 (the TypeScript library). For the same schema and options this crate
  writes the same JSON value (§9.3).
- **Scope:** generating JSON Type Definition ([RFC 8927](https://www.rfc-editor.org/rfc/rfc8927))
  style documents from a GraphQL type system, in a full form (§4) and a
  minified form (§5). The crate does not validate JSON against those
  documents, and it does not read GraphQL operations (queries), only the type
  system.
- **Crate:** `graphql-jtd` 0.3.0, Rust 2021, `rust-version = "1.85"`.
  Dependencies: `apollo-compiler` 1.30 or later (1.33.1 in `Cargo.lock`),
  `indexmap` 2 (with `serde`), `serde`, `serde_json`, `tracing` 0.1.
  `unsafe_code` is forbidden and `missing_docs` warns.

## Contents

1. [Core concepts](#1-core-concepts)
2. [Input model](#2-input-model)
3. [The mapping pipeline](#3-the-mapping-pipeline)
4. [Full form](#4-full-form)
5. [Minified form](#5-minified-form)
6. [Options and callbacks](#6-options-and-callbacks)
7. [Public API reference](#7-public-api-reference)
8. [Errors and diagnostics](#8-errors-and-diagnostics)
9. [Invariants](#9-invariants)
10. [Differences from 3.x and from the TypeScript library](#10-differences-from-3x-and-from-the-typescript-library)
11. [Tests, fixtures and golden checks](#11-tests-fixtures-and-golden-checks)

---

## 1. Core concepts

| Term | TypeScript (4.0.0) | graphql-jtd (Rust) |
| --- | --- | --- |
| **Schema** | a graphql-js `GraphQLSchema` | an `apollo_compiler::Schema`, built from SDL by `parse_schema` or supplied by the caller |
| **Definition** | `IJtd` / `IJtdMin` | `Jtd` (full) / `JtdMin` (minified): one JSON object describing a type, a field, an argument or a list item |
| **Root document** | `IJtdRoot` / `IJtdMinRoot` | `JtdRoot` / `JtdMinRoot`: root metadata, the non-root definitions, and the root types |
| **Type keyword** | `JtdType` / `JtdMinType` | `JtdType` / `JtdMinType` (§4.1, §5.1) |
| **Root metadata** | the root `metadata` object | `RootMetadata` (§4.5) |
| **Current object** | `JtdCurrentObject` (`type`, `data`) | `CurrentObject` (`kind`, `name`, `definition`, `schema`, `field`) (§6.1) |
| **Options** | `generateJTDOptions` / `generateJTDMinOptions` | `JtdOptions` / `JtdMinOptions`, both aliases of `Options<'a, J, T>` (§6) |

Two forms are written from the same schema:

- the **full form** uses JTD's own keyword names (`type`, `ref`, `elements`,
  `properties`, `optionalProperties`, `nullable`, `discriminator`, `mapping`,
  `enum`, `metadata`) plus a non-standard `arguments`;
- the **minified form** uses short keys (`t`, `ref`, `el`, `p`, `rq`, `d`,
  `mp`, `em`, `md`, `args`) and short type keywords, and puts every field in
  `p` whatever its nullability.

Neither form is a strict RFC 8927 schema: both add `unknown` / `u` as a type
keyword, `arguments` / `args`, and keys the RFC does not define on the root
(§4.5, §5.5).

---

## 2. Input model

### 2.1 Sources

A generator takes either:

- **SDL** (`&str`), through `generate_jtd_from_sdl` /
  `generate_jtd_min_from_sdl`, which call `parse_schema` first (parse and
  validate); or
- an **`apollo_compiler::Schema`**, through `generate_jtd_from_schema` /
  `generate_jtd_min_from_schema`. These do **not** validate the schema; call
  `validate_schema` (§2.2) first for a schema built some other way. The crate
  re-exports `apollo_compiler`, so callers can name its types without
  depending on it themselves.

### 2.2 `parse_schema` and `validate_schema`

```rust
pub fn parse_schema(sdl: &str) -> Result<Schema, Error>;
pub fn validate_schema(schema: &Schema) -> Result<(), Error>;
```

- `parse_schema` calls `Schema::parse(sdl, "schema.graphql")`, then
  `validate_schema`. The source name `schema.graphql` appears in error
  messages.
- A syntax error or a build error (for example two definitions of the same
  type) is `Error::Parse` (§8.1).
- `validate_schema` runs apollo-compiler's schema validation (`Schema::validate`
  on a clone) and returns `Error::Invalid` with **every** diagnostic, each with
  its source location, for example an undefined type, an object or interface
  with no fields, an input type used as an output type or an output type as an
  argument, a union member that is not an object type, an object missing an
  interface's fields, or a root type that is not an object type.
- One rule is skipped: like graphql-js `buildSchema`, a schema with **no query
  type** is accepted (the `required_input` fixture has only a `Mutation`).
  Such a schema still fails if anything else is wrong with it.

### 2.3 What is read from the schema

| Schema element | Used |
| --- | --- |
| Object types | yes: fields, field arguments, `implements` |
| Input object types | yes: input fields |
| Interface types | yes: fields, field arguments; implementing object types |
| Union types | yes: members, in declaration order |
| Enum types | yes: value names, in declaration order |
| Scalar types | only as field / argument types (no definition of their own) |
| Type extensions (`extend type …`) | yes, as merged by apollo-compiler: extension fields follow the original fields (`Post.views` in `edge_cases`) |
| Schema definition (`schema { query: … }`) | yes: the root type names. Without one, apollo-compiler's implicit roots apply (types named `Query`, `Mutation`, `Subscription`) |
| Introspection types (names starting with `__`) | skipped |
| Directives (definitions and applications) | ignored; a type used only by a directive argument (`TagFilter` in `edge_cases`) is still defined, like every other type |
| Argument default values | ignored (`first: Int = 10` maps like `first: Int`) |
| Descriptions, deprecation | ignored; deprecated enum values are still listed |

### 2.4 Type order

Types are visited in the order of `schema.types` (apollo-compiler's
definition order), grouped by kind:

1. input objects,
2. objects,
3. interfaces,
4. unions,
5. enums.

Within each group, definition order is kept. Root types are visited with the
other objects and then moved to the root's `optionalProperties` / `p` (§3.4).
The fixtures confirm that this order matches the TypeScript library's for the
cases they cover (for example `edge_cases`: `TagFilter`, `PostFilter`,
`UserFilter`, `Unreferenced`, `User`, `Post`, `Node`, `SearchResult`,
`Level`).

---

## 3. The mapping pipeline

Both forms follow the same pipeline; only the keys differ. `full::*` and
`min::*` are parallel implementations of it.

### 3.1 Targets

For every field or argument, the **innermost named type** (`T` in `[[T!]]!`)
is classified against the schema:

| Innermost type | Target | Named definition (full / min) |
| --- | --- | --- |
| `Int` | scalar | `{"type":"int32"}` / `{"t":"i32"}` |
| `Float` | scalar | `{"type":"float32"}` / `{"t":"f32"}` |
| `String` | scalar | `{"type":"string"}` / `{"t":"st"}` |
| `Boolean` | scalar | `{"type":"boolean"}` / `{"t":"b"}` |
| `ID` | scalar | `{"type":"string","metadata":{"id":true}}` / `{"t":"st","md":{"id":true}}` |
| any other scalar | scalar | the custom scalar resolver's keyword (§6.2); if there is no resolver or it returns `None`: `unknown` / `u`, and an error is logged (§8.2) |
| object, input object, interface, union, enum | ref | `{"ref":"<Name>"}` |
| a name the schema does not define | unknown | `unknown` / `u`, and an error is logged (§8.2) |

The last row can only arise for a `Schema` passed straight to
`generate_*_from_schema` without `validate_schema`: SDL input is validated,
and validation rejects a reference to an undefined type.

### 3.2 Wrapping: lists and non-null

The named definition is then wrapped once per list level, outermost last,
and nullability is recorded at **every** level, items included:

- each list level `[…]` becomes a definition whose only content is
  `elements` (full) / `el` (min) holding the next level in;
- full form: every level gets `nullable: true` when that level is nullable
  and `nullable: false` when it is non-null (`!`);
- minified form: every non-null level gets `rq: true`; a nullable level gets
  no `rq` key.

So `posts: [Post!]!` is

```json
{"elements":{"ref":"Post","nullable":false},"nullable":false}
```

in the full form and `{"el":{"ref":"Post","rq":true},"rq":true}` in the
minified form, and `matrix: [[Int!]]!` is

```json
{"elements":{"elements":{"type":"int32","nullable":false},"nullable":true},"nullable":false}
```

/ `{"el":{"el":{"t":"i32","rq":true}},"rq":true}`.

Metadata produced for the named type (for example `id: true`) stays on the
innermost level; it is not copied to the list levels.

### 3.3 Post-processing and arguments

For each field, in schema order:

1. For object and interface **fields** only, the field's arguments are mapped
   first, in declaration order, each with steps 2–3 below (an argument has no
   arguments of its own), with `CurrentObject::field` set to the field's name
   (§6.1). A field with no arguments gets none: `arguments` / `args` is
   `None`.
2. The named definition is built (§3.1) and wrapped (§3.2), and the mapped
   arguments, if any, are put in `arguments` (full) / `args` (min) on the
   outermost level.
3. If a scalar post-processor is set, it runs **once**, on that outermost
   definition (§6.3). It may change the definition in place (arguments
   included), replace it, or leave it. Its result is final: the generator
   adds nothing to it afterwards.
4. Full form only: the field is placed by its final `nullable` (§4.4).

Input object fields and arguments never have `arguments` / `args`.

So for `item(id: ID!, tags: [String]): Item` the post-processor is called for
`id` (argument), `tags` (argument), then `item` (field, already holding both
arguments).

### 3.4 Assembling the root

The generators build a list of type definitions (`create_types`, §7.3) and
pass it, with the schema's root names, to `generate_jtd_from_types` /
`generate_jtd_min_from_types`, which:

- check the names first: a definition without metadata or without a name
  (`metadata.name` / `md.n`) is `Error::Unnamed { index }`, and a name used
  twice (whether the definitions are roots or not) is
  `Error::DuplicateName { name, indices }` with the positions of the first two
  uses (§8.1). Nothing is dropped or overwritten;
- put a definition whose `metadata.rootElement` / `md.re` is `true` in the
  root's `optionalProperties` / `p`, and every other one in `definitions` /
  `def`, keyed by its name;
- keep the list order.

`generate_*_from_schema` assembles the same way without the check, since type
names in a schema are unique, so it stays infallible.

The root names come from the schema definition (`query`, `mutation`,
`subscription`); a root that the schema lacks is left out (§4.5).

---

## 4. Full form

### 4.1 Type keywords (`JtdType`)

| Variant | JSON | Written by the generator for |
| --- | --- | --- |
| `Boolean` | `boolean` | `Boolean` |
| `String` | `string` | `String`, `ID` |
| `Timestamp` | `timestamp` | resolver result only |
| `Float32` | `float32` | `Float` |
| `Float64` | `float64` | resolver result only |
| `Int8` / `Uint8` | `int8` / `uint8` | resolver result only |
| `Int16` / `Uint16` | `int16` / `uint16` | resolver result only |
| `Int32` | `int32` | `Int` |
| `Uint32` | `uint32` | resolver result only |
| `Unknown` | `unknown` | an unresolved custom scalar or undefined type (not an RFC 8927 keyword) |
| `Custom(String)` | the string as-is | resolver result only |

`JtdType` serialises as its string. `From<&str>` / `From<String>` and
deserialisation map a known keyword to its variant and anything else to
`Custom`; `as_str()` and `Display` give the keyword.

### 4.2 Definition keys (`Jtd`)

Every key is optional and omitted when `None`. Keys are written in this order
(the struct's field order):

| Key | Rust field | Type | Produced on |
| --- | --- | --- | --- |
| `type` | `type_` | `JtdType` | scalar leaves |
| `ref` | `ref_` | `String` | object, input object, interface, union and enum leaves; union mapping entries |
| `elements` | `elements` | `Box<Jtd>` | each list level |
| `metadata` | `metadata` | `JtdMetadata` | type definitions; `ID` leaves |
| `enum` | `enum_` | `Vec<String>` | enum definitions |
| `properties` | `properties` | `JtdDict` | object, input object and interface definitions (always present, possibly `{}`) |
| `optionalProperties` | `optional_properties` | `JtdDict` | the same (always present, possibly `{}`) |
| `nullable` | `nullable` | `bool` | every field / argument level |
| `values` | `values` | `Box<Jtd>` | never by the generator (kept for `IJtd` parity) |
| `discriminator` | `discriminator` | `String` | union definitions: always `"__typename"` |
| `mapping` | `mapping` | `JtdDict` | union definitions |
| `arguments` | `arguments` | `JtdDict` | object and interface fields with at least one argument |

`JtdDict` is `IndexMap<String, Jtd>`: insertion order is kept and written.

### 4.3 Metadata (`JtdMetadata`)

| Key | Rust field | Set to |
| --- | --- | --- |
| `name` | `name` | the type name, on object, input object, interface, union and enum definitions |
| `rootElement` | `root_element` | `true` on the query, mutation and subscription types; absent otherwise |
| `id` | `id` | `true` on the leaf of an `ID` field or argument |
| `interface` | `interface` | `true` on interface definitions |
| `union` | `union` | `true` on union definitions |
| `implementations` | `implementations` | on interface definitions: the **object** types that list the interface in `implements`, in definition order (possibly `[]`) |
| *(anything else)* | `extra: IndexMap<String, Value>` | flattened into the object; never set by the generator, available to post-processors |

### 4.4 Definitions by GraphQL kind

**Object and input object.**

```json
{"metadata":{"name":"Post"},"properties":{…},"optionalProperties":{…}}
```

Each field's definition (§3) goes in `optionalProperties` if its final
`nullable` (after the post-processor) is `Some(true)`, and in `properties`
otherwise. So a post-processor that changes or removes `nullable` changes
the placement; a definition with no `nullable` goes in `properties` (as in
the TypeScript library, where `!typeDef.nullable` decides). Fields keep their
schema order within each map.

**Interface.** As an object, with `metadata.interface: true` and
`metadata.implementations`. Interface fields carry `arguments` like object
fields:

```json
{"metadata":{"name":"Node","interface":true,"implementations":["User","Post"]},
 "properties":{"id":{"type":"string","metadata":{"id":true},"nullable":false}},
 "optionalProperties":{}}
```

**Union.**

```json
{"metadata":{"name":"SearchResult","union":true},"discriminator":"__typename",
 "mapping":{"User":{"ref":"User"},"Post":{"ref":"Post"}}}
```

`mapping` has one entry per member, in declaration order, each a bare `ref`
(no `nullable`).

**Enum.** `{"metadata":{"name":"Level"},"enum":["LOW","HIGH"]}`, values in
declaration order.

**Scalar.** No definition. Scalars appear only as leaves (§3.1).

**Root types.** As objects, with `metadata.rootElement: true`:

```json
{"metadata":{"name":"Mutation","rootElement":true},"properties":{},
 "optionalProperties":{"crateChild":{"ref":"Child","nullable":true,
   "arguments":{"input":{"ref":"ChildInput","nullable":true}}}}}
```

A type is a root if its name is the schema definition's `query`, `mutation`
or `subscription`, whatever it is called (`RootQuery` in `edge_cases`).

**Arguments.** `arguments` maps each argument name, in declaration order, to
a definition built exactly like a field's (§3.1–3.3), including `nullable`
and the post-processor. Arguments are not split into required and optional.

### 4.5 Root document (`JtdRoot`)

Keys, always all three, in this order:

| Key | Rust field | Content |
| --- | --- | --- |
| `metadata` | `metadata: RootMetadata` | the root type names |
| `definitions` | `definitions: JtdDict` | every non-root object, input object, interface, union and enum, by name |
| `optionalProperties` | `optional_properties: JtdDict` | the root types, by name |

`RootMetadata` has keys `mutation`, `query`, `subscription` (in that order),
each the root type's name and omitted when the schema has no such root, plus
a flattened `extra: IndexMap<String, Value>` that the generator never sets.
For example `required_input` gives `"metadata":{"mutation":"Mutation"}` and
`edge_cases` gives
`{"mutation":"RootMutation","query":"RootQuery","subscription":"RootSubscription"}`.
The same `RootMetadata` type is used by both forms.

---

## 5. Minified form

### 5.1 Type keywords (`JtdMinType`)

| Variant | JSON | Full-form equivalent |
| --- | --- | --- |
| `Boolean` | `b` | `boolean` |
| `String` | `st` | `string` |
| `Timestamp` | `tz` | `timestamp` |
| `Float32` / `Float64` | `f32` / `f64` | `float32` / `float64` |
| `Int8` / `Uint8` | `i8` / `ui8` | `int8` / `uint8` |
| `Int16` / `Uint16` | `i16` / `ui16` | `int16` / `uint16` |
| `Int32` / `Uint32` | `i32` / `ui32` | `int32` / `uint32` |
| `Unknown` | `u` | `unknown` |
| `Custom(String)` | the string as-is | |

Conversions and serialisation behave as for `JtdType` (§4.1). There is no
conversion between `JtdType` and `JtdMinType`; each form's resolver returns
its own keyword type.

### 5.2 Definition keys (`JtdMin`)

All optional, omitted when `None`, written in this order:

| Key | Rust field | Full-form equivalent |
| --- | --- | --- |
| `t` | `t: JtdMinType` | `type` |
| `ref` | `ref_` | `ref` |
| `el` | `el: Box<JtdMin>` | `elements` |
| `md` | `md: JtdMinMetadata` | `metadata` |
| `em` | `em: Vec<String>` | `enum` |
| `p` | `p: JtdMinDict` | `properties` **and** `optionalProperties` |
| `rq` | `rq: bool` | `nullable`, inverted; only `true` is written |
| `v` | `v: Box<JtdMin>` | `values` (never produced) |
| `d` | `d: String` | `discriminator` |
| `mp` | `mp: JtdMinDict` | `mapping` |
| `args` | `args: JtdMinDict` | `arguments` |

`JtdMinDict` is `IndexMap<String, JtdMin>`.

### 5.3 Metadata (`JtdMinMetadata`)

| Key | Rust field | Full-form equivalent |
| --- | --- | --- |
| `n` | `n` | `name` |
| `re` | `re` | `rootElement` |
| `id` | `id` | `id` |
| `if` | `interface` | `interface` |
| `un` | `un` | `union` |
| `im` | `im` | `implementations` |
| *(anything else)* | `extra` | flattened |

### 5.4 Definitions by GraphQL kind

Identical to §4.4 with the short keys, except:

- **objects, input objects, interfaces and root types** have a single `p`
  holding every field in schema order, nullable or not; nullability is only
  visible through `rq`. `p` is always present, possibly `{}`;
- a nullable level has no `rq` key, so `tags: [String]` is `{"el":{"t":"st"}}`.

Examples (from `tests/it/min.rs`):

```json
{"md":{"n":"Node","if":true,"im":["User"]},"p":{"id":{"t":"st","md":{"id":true},"rq":true}}}
{"md":{"n":"SearchResult","un":true},"d":"__typename","mp":{"User":{"ref":"User"}}}
{"md":{"n":"Level"},"em":["LOW","HIGH"]}
```

### 5.5 Root document (`JtdMinRoot`)

Always all three keys, in this order: `md` (`RootMetadata`, §4.5), `def`
(non-root definitions by name), `p` (root types by name). The root metadata
keys are **not** shortened: they are `mutation`, `query`, `subscription`.

---

## 6. Options and callbacks

```rust
pub struct Options<'a, J, T> {
    pub custom_scalar_resolver: Option<Box<CustomScalarResolver<'a, T>>>,
    pub scalar_post_processor: Option<Box<ScalarPostProcessor<'a, J>>>,
}
pub type JtdOptions<'a> = Options<'a, Jtd, JtdType>;
pub type JtdMinOptions<'a> = Options<'a, JtdMin, JtdMinType>;

impl<'a, J, T> Options<'a, J, T> {
    pub fn new() -> Self;   // same as Default: neither callback set
    pub fn custom_scalar_resolver(
        self, f: impl Fn(&str, &Type, &CurrentObject<'_>) -> Option<T> + 'a) -> Self;
    pub fn scalar_post_processor(
        self, f: impl Fn(&mut J, &str, &Type, &CurrentObject<'_>, bool) -> Option<J> + 'a) -> Self;
}
```

- Both fields are public, so options can also be built with a struct
  literal. Calling a builder method twice keeps the last callback.
- Callbacks are `Fn` (not `FnMut`) and may borrow for `'a`. They are not
  required to be `Send` or `Sync`, so `Options` is neither in general.
- `Debug` prints only whether each callback is set.
- `Type` is `apollo_compiler::schema::Type`.

### 6.1 `CurrentObject` and `ObjectKind`

```rust
#[derive(Clone, Copy, Debug)]
pub struct CurrentObject<'a> {
    pub kind: ObjectKind,
    pub name: &'a str,
    pub definition: &'a ExtendedType,
    pub schema: &'a Schema,
    pub field: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind { Object, InputObject, Interface }
```

`CurrentObject` is the type that holds the field (or the field whose argument
is) being mapped. `kind` is `Object` for object types (root types included),
`InputObject` for input objects and `Interface` for interfaces.
`ObjectKind::type_tag()` returns the graphql-js class name the TypeScript
library reports as `currentObject.type`: `"GraphQLObjectType"`,
`"GraphQLInputObjectType"` or `"GraphQLInterfaceType"`. `name` and
`definition` stand in for TypeScript's `currentObject.data`; `schema` allows
looking up other types. `field` is `None` while a field is mapped and the
field's name while one of its arguments is mapped, so callbacks can tell an
argument `id` from a field `id` (TypeScript has no equivalent; there both
look the same).

### 6.2 Custom scalar resolver

```rust
pub type CustomScalarResolver<'a, T> =
    dyn Fn(&str, &Type, &CurrentObject<'_>) -> Option<T> + 'a;
```

- **Called** for every field and argument whose innermost named type is a
  scalar other than `Int`, `Float`, `String`, `Boolean` and `ID`. It is never
  called for built-in scalars, refs or undefined types.
- **Arguments:** the field or argument name; the innermost named type as a
  `Type::Named` with every non-null and list wrapper removed (so
  `ty.to_string()` and `ty.inner_named_type()` are both the scalar's name,
  even for `[[Date!]]`); the current object.
- **Result:** `Some(keyword)` becomes the leaf's `type` / `t`. `None` gives
  `unknown` / `u` and logs `no scalar type found for <Scalar>` (§8.2).
- It is called once per field or argument occurrence; nothing is cached
  between occurrences. Calls follow the order of §3.3: a field's arguments
  before the field. `current.field` is set for an argument, as for the
  post-processor (§6.1).

### 6.3 Scalar post-processor

```rust
pub type ScalarPostProcessor<'a, J> =
    dyn Fn(&mut J, &str, &Type, &CurrentObject<'_>, bool) -> Option<J> + 'a;
```

- **Called** once for every field (object, input object, interface) and every
  field argument, whatever its type — despite the name, not only for scalars.
- **Arguments:** the outermost wrapped definition (§3.2), mutable; the field
  or argument name; the innermost named type (as for the resolver); the
  current object, with `field` set for an argument (§6.1); `is_scalar`,
  `true` when the innermost type is a scalar defined in the schema (built-in
  or custom) and `false` for refs and undefined types.
- **Order:** a field's arguments are post-processed before the field, in
  declaration order; the field's definition then already holds them in
  `arguments` / `args` (§3.3).
- **Result:** `None` keeps the (possibly changed in place) definition;
  `Some(new)` replaces it, arguments included: a replacement without
  `arguments` / `args` leaves the field without them. The result is final;
  only its `nullable` is read afterwards, for full-form placement (§4.4).
  TypeScript callbacks that return the same object they were given
  correspond to changing in place and returning `None`.
- For a list field, the definition it receives is the outer list level; the
  leaf (and its `metadata`, such as `id`) is inside `elements` / `el`.

---

## 7. Public API reference

### 7.1 Crate root

```rust
pub use apollo_compiler;
pub use context::{CurrentObject, CustomScalarResolver, ObjectKind, Options, ScalarPostProcessor};
pub use full::{generate_jtd_from_schema, generate_jtd_from_types};
pub use min::{generate_jtd_min_from_schema, generate_jtd_min_from_types};
pub use types::*;   // Jtd, JtdDict, JtdMetadata, JtdRoot, JtdType,
                    // JtdMin, JtdMinDict, JtdMinMetadata, JtdMinRoot, JtdMinType,
                    // RootMetadata

pub type JtdOptions<'a> = Options<'a, Jtd, JtdType>;
pub type JtdMinOptions<'a> = Options<'a, JtdMin, JtdMinType>;

pub enum Error { Parse(String), Invalid(String), DuplicateName { .. }, Unnamed { .. } }
pub fn parse_schema(sdl: &str) -> Result<Schema, Error>;
pub fn validate_schema(schema: &Schema) -> Result<(), Error>;
pub fn generate_jtd_from_sdl(sdl: &str, options: &JtdOptions<'_>) -> Result<JtdRoot, Error>;
pub fn generate_jtd_min_from_sdl(sdl: &str, options: &JtdMinOptions<'_>) -> Result<JtdMinRoot, Error>;
```

### 7.2 Generators

| Rust | TypeScript | Notes |
| --- | --- | --- |
| `generate_jtd_from_schema(&Schema, &JtdOptions) -> JtdRoot` | `generateJDTFromSchema(schema, options)` | infallible |
| `generate_jtd_min_from_schema(&Schema, &JtdMinOptions) -> JtdMinRoot` | `generateJDTMinFromSchema(schema, options)` | infallible |
| `generate_jtd_from_sdl(&str, &JtdOptions) -> Result<JtdRoot, Error>` | — | `parse_schema` (parse and validate) then `generate_jtd_from_schema` |
| `generate_jtd_min_from_sdl(&str, &JtdMinOptions) -> Result<JtdMinRoot, Error>` | — | `parse_schema` (parse and validate) then `generate_jtd_min_from_schema` |
| `generate_jtd_from_types(Vec<Jtd>, RootMetadata) -> Result<JtdRoot, Error>` | `generateJTDFromTypes(types, metadata)` | checks names, §3.4 |
| `generate_jtd_min_from_types(Vec<JtdMin>, RootMetadata) -> Result<JtdMinRoot, Error>` | `generateJTDMinFromTypes(types, metadata)` | checks names, §3.4 |

`generate_jtd_from_schema(s, o)` equals
`generate_jtd_from_types(full::create_types(s, o), <root names of s>).unwrap()`
(which cannot fail for a schema), and likewise for the minified form. The TypeScript names keep the upstream
`JDT` spelling only in the TypeScript column; every Rust name uses `jtd`.

### 7.3 `full` and `min` modules

```rust
// full
pub fn create_types(schema: &Schema, options: &JtdOptions<'_>) -> Vec<Jtd>;
pub fn create_arguments(args: &[Node<InputValueDefinition>], current: &CurrentObject<'_>,
                        options: &JtdOptions<'_>) -> Option<JtdDict>;
// min
pub fn create_types(schema: &Schema, options: &JtdMinOptions<'_>) -> Vec<JtdMin>;
pub fn create_arguments(args: &[Node<InputValueDefinition>], current: &CurrentObject<'_>,
                        options: &JtdMinOptions<'_>) -> Option<JtdMinDict>;
```

- `create_types` (`createTypes`) returns one definition per user type, in the
  order of §2.4, root types included (marked by `rootElement` / `re`).
- `create_arguments` (`createArguments`) maps a field's arguments as in §3.3
  (each post-processed) and returns `None` for an empty slice. `current` is
  passed to the callbacks as given; the generators set its `field` to the
  field's name. Each module also re-exports its
  generators (`full::generate_jtd_from_schema`, …).

### 7.4 Data types

All of `Jtd`, `JtdMin`, `JtdMetadata`, `JtdMinMetadata`, `RootMetadata`,
`JtdRoot` and `JtdMinRoot` derive `Clone`, `Debug`, `Default`, `PartialEq`,
`Serialize` and `Deserialize`, with public fields. `JtdType` and `JtdMinType`
derive `Clone`, `Debug`, `PartialEq`, `Eq`, `Hash` and implement `Display`,
`From<&str>`, `From<String>`, `Serialize` and `Deserialize` by hand. The
types mirror `IJtd` / `IJtdMin` / `IJtdRoot` / `IJtdMinRoot` from
`@azerothian/jtd-types`.

Deserialising accepts every key the serialiser writes; unknown metadata keys
go to `extra`. Unknown keys on `Jtd`, `JtdMin` and the roots are ignored
(serde's default), so they do not survive a round trip.

---

## 8. Errors and diagnostics

### 8.1 `Error`

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Parse(String),
    Invalid(String),
    DuplicateName { name: String, indices: (usize, usize) },
    Unnamed { index: usize },
}
impl Display for Error;
impl std::error::Error for Error;
```

| Variant | Returned by | When | `Display` |
| --- | --- | --- | --- |
| `Parse` | `parse_schema`, `generate_*_from_sdl` | syntax error or schema build error | `cannot parse the GraphQL schema:` then the diagnostics |
| `Invalid` | `validate_schema`, `parse_schema`, `generate_*_from_sdl` | the schema is not valid GraphQL (§2.2) | `invalid GraphQL schema:` then the diagnostics |
| `DuplicateName` | `generate_*_from_types` | two definitions share a name (§3.4) | ``duplicate definition name `A` (definitions 0 and 2)`` |
| `Unnamed` | `generate_*_from_types` | a definition has no name (§3.4) | `definition 1 has no name` |

The diagnostics are apollo-compiler's, rendered without colour, one report
per problem with the file name, line, column and the source line, for
example (abridged):

```text
invalid GraphQL schema:
Error: cannot find type `A` in this document
   ╭─[ schema.graphql:1:17 ]
 1 │ type Query { a: A }
   │                 ╰── not found in this scope
```

The generators that take a `Schema` return no error: every schema produces a
document.

### 8.2 Logged errors

Problems the TypeScript library logs with `debug` (`graphql-jtd:error`) are
logged through `tracing` at `ERROR` level with target `graphql_jtd`, and
generation continues:

| Message | When | Output |
| --- | --- | --- |
| `no scalar type found for <Scalar>` | a custom scalar with no resolver, or the resolver returned `None` | `unknown` / `u` |
| `unknown gql type <Type>` | the innermost named type is not defined in the schema (only possible for an unvalidated `Schema`, §3.1) | `unknown` / `u` |

Nothing else is logged. No subscriber is installed by the crate; without one
these messages are dropped.

---

## 9. Invariants

### 9.1 Behaviour

1. **Total.** The generators never panic on any input, and
   `generate_*_from_schema` never fails; `src/` contains no `unwrap`,
   `expect`, `panic!` or `unreachable!`. Bad input is an `Error` (§8.1).
2. **Deterministic.** The same schema and options give byte-identical JSON:
   all maps are `IndexMap`s filled in schema order (§2.4), and struct field
   order fixes key order within each object.
3. **No mutation of the input.** The schema is only borrowed.
4. **Every level carries nullability** in the full form (`nullable` is
   `Some` at each field, argument and list-item level the generator writes),
   and every non-null level carries `rq: true` in the minified form.
5. **Every ref resolves**, for a validated schema (all SDL input): a `ref` is
   only written for a type the schema defines as an object, input object,
   interface, union or enum, and every such type gets a definition (in
   `definitions` / `def`, or among the roots).
6. **Root partition.** A type is in exactly one of `definitions` /
   `optionalProperties` (`def` / `p`); roots are exactly the types named by
   the schema definition. No definition is ever overwritten: names are
   unique in a schema, and `generate_*_from_types` rejects duplicates.
7. **Callbacks see the innermost named type**, never a list or non-null
   wrapper (§6.2, §6.3).
8. **One post-processor call per field or argument**, on the outermost
   definition, arguments before their field; its result is final (§6.3).
9. **Full and minified forms agree.** For the same schema, the two forms have
   the same type set, field set and order, refs, enum values and metadata;
   they differ only in key names, `rq` vs `nullable`, and the single `p` vs
   `properties` / `optionalProperties` split.
10. **Serde round trip.** Serialising a generated root and deserialising it
    gives an equal value (tested for `edge_cases`, both forms).

### 9.2 What is not checked

- A `Schema` passed straight to `generate_*_from_schema` is not validated
  (§2.1); for one that is invalid, references to undefined types map to
  `unknown` (§3.1) and the document may have dangling `ref`s. Call
  `validate_schema` first.
- A resolver or post-processor may write anything, including `Custom`
  keywords and keys that break the invariants above; the crate does not check
  callback output.
- `generate_*_from_types` checks names (§3.4) but not the definitions
  themselves, for example that refs resolve.
- `values` / `v` and the `extra` maps of `RootMetadata` are never written by
  the schema generators. They are kept on purpose: `values` / `v` mirror
  `IJtd` / `IJtdMin` (GraphQL has no map type to produce them), so other
  documents deserialise without loss, and `extra` lets callers of
  `generate_*_from_types` add their own root metadata.

### 9.3 Parity with the TypeScript library

For every schema and option set in §11.2, the JSON value equals what
`@azerothian/graphql-jtd` 4.0.0 writes. The output for a valid schema
without a post-processor is the TypeScript library's in every case; the
post-processor differences are in §10.2. The comparison is by **value**, not
bytes: where a TypeScript callback rebuilds an object with a spread
(`{...metadata, name}`), JavaScript may order keys differently than this
crate, which always writes struct fields in declaration order (in
`relay.*.post`, `name` before `id`).

---

## 10. Differences from 3.x and from the TypeScript library

### 10.1 Changes from 3.x

This crate implements the 4.0.0 behaviour. 4.0.0 (and this crate) fixed
these 3.x behaviours:

| Case | 3.x | 4.0.0 and this crate | Covered by |
| --- | --- | --- | --- |
| `[T!]`, `[[T]]` | item definition left empty (`{}`) | items mapped at every depth (§3.2) | `lists_keep_their_item_type_at_every_level` |
| `[T]` | items have no `nullable` (in JTD, "not nullable") | items have `nullable: true` / `false` | same |
| interface and union fields | no type, only `nullable` | `ref`, with interface and union definitions (§4.4) | `interfaces_and_unions_are_refs_with_definitions` |
| minified enum values | written as `enum` (the types say `em`) | written as `em` | `enum_values_are_written_as_em` |
| root metadata | `query` and `mutation` only | also `subscription` | `root_metadata_names_subscription` |
| resolver / post-processor `type` | the type with one non-null and one list removed (could still be a list) | always the innermost named type | `custom_scalar_resolver_sees_the_named_type_inside_lists` |

### 10.2 Differences from the TypeScript library

| TypeScript 4.0.0 | graphql-jtd | Why |
| --- | --- | --- |
| Input is a code-first graphql-js `GraphQLSchema`. | Input is SDL or an `apollo_compiler::Schema`. SDL is validated (§2.2); a schema with no query type is accepted, like `buildSchema`. | Rust has no graphql-js |
| `scalarPostProcessor` runs before a field's `arguments` are attached; any `arguments` it sets are overwritten. Arguments look like fields to it. | The field's definition already holds its post-processed arguments, which it may change, remove or replace; `current.field` names the field while its arguments are processed (§3.3, §6.3). | Well-defined order: the callback has the last word |
| `generateJTDFromTypes` keeps the last definition of a name and skips unnamed ones. | `generate_*_from_types` returns `Error::DuplicateName` / `Error::Unnamed` (§3.4). | Never drop or overwrite silently |
| `customScalarResolver(name, type, obj)` returns a keyword or `undefined`. | Returns `Option<JtdType>` / `Option<JtdMinType>`. | Typed keywords |
| `scalarPostProcessor` returns the definition (same or new) or `undefined`. | Changes `&mut J` in place and returns `None`, or returns `Some(new)`. | Ownership |
| `currentObject.type` / `currentObject.data` | `obj.kind.type_tag()` / `obj.definition`, plus `obj.name` and `obj.schema`; `kind` can be `Interface`. | |
| `type` passed to callbacks is a graphql-js type. | An apollo-compiler `Type::Named`. | |
| Errors logged with `debug` (`graphql-jtd:error`). | Logged with `tracing`, target `graphql_jtd`, level error (§8.2). | |
| Keys of objects rebuilt by a callback follow JavaScript insertion order. | Keys follow struct field order (§9.3). | serde |
| No SDL entry points. | `parse_schema`, `generate_jtd_from_sdl`, `generate_jtd_min_from_sdl`, and the `Error` type. | Convenience |

---

## 11. Tests, fixtures and golden checks

All tests are in one integration test binary, `it` (`tests/it/main.rs`,
declared as `[[test]]` in `Cargo.toml`), plus the doc test in `src/lib.rs`.
`tests/it/main.rs` provides `fixture(name)` (reads `tests/fixtures/<name>`)
and `schema(name)` (parses `tests/fixtures/<name>.graphql` with
`parse_schema`).

### 11.1 Unit-style tests

| File | Covers |
| --- | --- |
| `tests/it/full.rs` | Port of the TypeScript `__tests__/jtd.test.ts` for the full form: root elements and root metadata (`demo`), arguments, input and result definitions and enum values, `Boolean`, custom scalars with and without a resolver, `ID` metadata (and its absence on `String`), the post-processor changing `metadata.name` in place (`relay`), a required input field and a schema with no query type (`required_input`); plus the 4.0.0 cases on an inline `SHAPES` schema: list items at every depth with `nullable`, interface and union refs with their exact definitions, the resolver receiving the innermost named type of `[[Date!]]`, and the subscription root |
| `tests/it/min.rs` | Port of `__tests__/min.test.ts`: the same cases for the minified form (with `rq` presence and absence), plus `em` for enum values |
| `tests/it/checks.rs` | Validation: undefined types (all three SDL entry points), other invalid schemas (input as output, output as argument, empty object, non-object union member, missing interface field, non-object root), every problem reported with its location, syntax and duplicate-type errors as `Parse`, no query type accepted (unless something else is wrong), `validate_schema` on a schema built elsewhere and the unvalidated `unknown` fallback. Names: `generate_*_from_types` placing unique names, rejecting duplicates (root or not) and unnamed definitions in both forms, and equal to `generate_*_from_schema` for `edge_cases`. Post-processor: call order (arguments, then their field), `current.field`, the field seeing post-processed arguments, removing them in place, a replacement dropping them, and `nullable` deciding placement |
| `src/lib.rs` (doc test) | The crate example: a resolver mapping `Date` to `timestamp`, `hello: String!` in `properties`, `when: Date` serialised as `{"type":"timestamp","nullable":true}` |

### 11.2 Golden fixtures (`tests/it/golden.rs`)

`tests/fixtures/*.graphql` are the input schemas:

| Schema | Exercises |
| --- | --- |
| `demo` | enum, input object of non-null built-ins, nullable object, `Query` and `Mutation` with list-of-input arguments |
| `custom` | a custom scalar (`GQLTDate`) and `ID` on `Query` |
| `relay` | a Relay-style connection graph, nullable `ID`s, lists of objects |
| `required_input` | non-null `ID` input field; a `Mutation` with no `Query` |
| `edge_cases` | a `schema {}` block naming custom roots declared after the types they use, `subscription`, a directive definition and application, an input used only by a directive, an unreferenced type, an interface with two implementations, a union, a custom scalar (`DateTime`), enum fields, argument defaults, nested lists (`[[Int]]`, `[String!]`, `[String]!`), mutually recursive inputs, and `extend type` |

Each case serialises a generated root with `serde_json::to_string`, appends
`"\n"`, and compares it **byte for byte** with `tests/fixtures/<case>.json`.
On a mismatch it first compares pretty-printed values (showing a diff when
they differ) and otherwise fails with "same JSON value, different key order",
so key order is part of the contract.

| Test | Cases (fixture names) | Options |
| --- | --- | --- |
| `without_options` | `<schema>.full`, `<schema>.min` for all five schemas | none |
| `custom_scalar_resolver` | `custom.full.resolver`, `custom.min.resolver`, `edge_cases.full.resolver`, `edge_cases.min.resolver` | resolver mapping `GQLTDate` and `DateTime` to `timestamp` / `tz` |
| `post_processor_changes_in_place` | `relay.full.post`, `relay.min.post` | post-processor setting `metadata.name` / `md.n` to `"parent"` on `parentId`, returning `None` |
| `post_processor_replaces` | `edge_cases.full.post`, `edge_cases.min.post` | post-processor that, for scalar fields named `id`, returns a copy with `owner` (`current.name`) and `kind` (`current.kind.type_tag()`) added to `extra` |
| `round_trips_through_serde` | — | `edge_cases`, both forms: serialise, deserialise, compare equal |

That is 18 JSON fixtures. After a deliberate output change, `BLESS=1 cargo
test` rewrites them (the `check` helper writes instead of comparing when
`BLESS` is set); review the diff before committing.

### 11.3 Checking against the TypeScript library (`scripts/check-against-ts`)

```sh
scripts/check-against-ts/run.sh [git ref | path to a local checkout]
```

- **Source:** with no argument, clones `github.com/Azerothian/graphql-jtd`
  and checks out `main`; with a git ref, that ref; with a directory, copies
  that checkout's tracked and untracked-but-not-ignored files.
- **Work area:** a temporary directory under `$TMPDIR` (default `/var/tmp`),
  removed on exit.
- **Requirements:** git, node and npx (checked up front; a missing one exits
  with status 2), and network access: it clones the TypeScript repository
  unless given a local checkout, and always installs its dependencies with
  pnpm from the npm registry.
- **Steps:** installs with `npx -y pnpm@9 install --frozen-lockfile`; copies
  `gen.test.ts` into the TypeScript repo's `__tests__/`; runs it with jest
  (`ts-jest`, diagnostics off) and `FIXTURES` pointing at a copy of
  `tests/fixtures/*.graphql`. `gen.test.ts` builds each schema with graphql-js
  `buildSchema` and writes the same 18 cases as §11.2, with equivalent
  callbacks (the resolver compares `type.toString()`; the post-processors use
  object spreads and `currentObject.data.name` / `currentObject.type`).
- **Comparison:** for each JSON file the TypeScript side wrote, a node
  script compares the parsed **values** (`util.isDeepStrictEqual`) with
  `tests/fixtures/<case>.json`, prints `same` or `DIFFERENT` per file, and
  exits non-zero if any differ or if the TypeScript side wrote nothing.
  Values rather than bytes are compared because of the key-order difference
  in §9.3.

The script is run by hand, after any change to the mapping: CI does not run
it, because it depends on a network install of the TypeScript library and
its toolchain.

### 11.4 CI

`.github/workflows/ci.yml` runs on pushes to `main` and on pull requests,
with the stable toolchain: `cargo fmt --check`, `cargo clippy --all-targets
--locked -- -D warnings`, and `cargo test --locked`.
