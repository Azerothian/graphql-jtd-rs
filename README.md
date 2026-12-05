# graphql-jtd

Generate [JSON Type Definition](https://www.rfc-editor.org/rfc/rfc8927) (RFC 8927)
style documents from a GraphQL schema, in a full form and a minified form.

A Rust port of [`@azerothian/graphql-jtd`](https://github.com/Azerothian/graphql-jtd)
4.x: for the same schema and options it produces the same JSON
(`scripts/check-against-ts/run.sh` checks this). 4.0.0 fixed the list,
interface and union handling of 3.x; see [Changes from 3.x](#changes-from-3x).

```toml
[dependencies]
graphql-jtd = { git = "https://github.com/Azerothian/graphql-jtd-rs" }
```

## Usage

```rust
use graphql_jtd::{generate_jtd_from_sdl, generate_jtd_min_from_sdl, JtdMinOptions, JtdOptions, JtdType};

let sdl = r#"
  scalar Date
  type Post { id: ID! title: String published: Date }
  type Query { post(id: ID!): Post }
"#;

// Full form
let options = JtdOptions::new()
    .custom_scalar_resolver(|_field, ty, _obj| {
        (ty.inner_named_type() == "Date").then_some(JtdType::Timestamp)
    });
let root = generate_jtd_from_sdl(sdl, &options)?;
println!("{}", serde_json::to_string_pretty(&root)?);

// Minified form
let min = generate_jtd_min_from_sdl(sdl, &JtdMinOptions::new())?;
println!("{}", serde_json::to_string(&min)?);
```

If you already have an `apollo_compiler::Schema` (re-exported as
`graphql_jtd::apollo_compiler`), call `generate_jtd_from_schema` /
`generate_jtd_min_from_schema` instead.

## API

| TypeScript                                          | Rust                                                 |
|-----------------------------------------------------|------------------------------------------------------|
| `generateJDTFromSchema(schema, options)`            | `generate_jtd_from_schema(&schema, &JtdOptions)`     |
| `generateJDTMinFromSchema(schema, options)`         | `generate_jtd_min_from_schema(&schema, &JtdMinOptions)` |
| `generateJTDFromTypes(types, metadata)`             | `generate_jtd_from_types(types, RootMetadata)` → `Result` |
| `generateJTDMinFromTypes(types, metadata)`          | `generate_jtd_min_from_types(types, RootMetadata)` → `Result` |
| `createTypes`, `createArguments`                    | `full::create_types`, `full::create_arguments` (and `min::…`) |
| `IJtd`, `IJtdRoot`, `JtdType`                       | `Jtd`, `JtdRoot`, `JtdType`                          |
| `IJtdMin`, `IJtdMinRoot`, `JtdMinType`              | `JtdMin`, `JtdMinRoot`, `JtdMinType`                 |
| `options.customScalarResolver(name, type, obj)`     | `.custom_scalar_resolver(\|name, ty, obj\| …)` → `Option<JtdType>` |
| `options.scalarPostProcessor(def, name, type, obj, isScalar)` | `.scalar_post_processor(\|def, name, ty, obj, is_scalar\| …)`: change `def` in place and return `None`, or return `Some(new)` |
| `currentObject.type` / `.data`                      | `obj.kind.type_tag()` / `obj.definition`, plus `obj.name`, `obj.schema` and `obj.field` (`kind` can also be `Interface`) |

`ty` is the field's innermost named type (`apollo_compiler::schema::Type`, with
every non-null and list wrapper removed). The post-processor runs once per field
or argument, on its outermost definition, and its result is final:

- a field's arguments are post-processed first, and the field's definition it
  receives already holds them in `arguments` / `args`, so it can change or
  remove them (a replacement it returns is used as it is);
- while an argument is post-processed, `obj.field` names the field it belongs
  to; for a field it is `None`;
- in the full form the field goes in `optionalProperties` when the final
  `nullable` is `true`, otherwise in `properties`.

SDL is validated (`parse_schema`, `validate_schema`): an undefined type, an
object type with no fields, an input type used as an output, and so on, are an
`Error::Invalid` carrying apollo-compiler's diagnostics with source locations.
Like graphql-js `buildSchema`, a schema with no query type is accepted.
`generate_*_from_types` returns `Error::DuplicateName` / `Error::Unnamed`
rather than overwriting or dropping a definition.

The TypeScript library logs errors with `debug` (`graphql-jtd:error`). This crate
logs the same messages through `tracing` at error level, with target `graphql_jtd`.

## Mapping

| GraphQL                         | Full                                    | Minified                  |
|---------------------------------|-----------------------------------------|---------------------------|
| `Int` / `Float`                 | `int32` / `float32`                     | `i32` / `f32`             |
| `String` / `Boolean`            | `string` / `boolean`                    | `st` / `b`                |
| `ID`                            | `string`, `metadata: {id: true}`        | `st`, `md: {id: true}`    |
| other scalars                   | resolver result, else `unknown`         | resolver result, else `u` |
| object, input object, interface, union, enum | `ref`                      | `ref`                     |
| `[T]` (any depth)               | `elements`                              | `el`                      |
| `T!` (at any level)             | `nullable: false`; a field goes in `properties` | `rq: true`        |
| `T` (at any level)              | `nullable: true`; a field goes in `optionalProperties` | (no `rq`)  |
| query/mutation/subscription types | root `optionalProperties`, `metadata.rootElement` | root `p`, `md.re` |
| everything else                 | root `definitions`                      | root `def`                |

For example `posts: [Post!]!` becomes:

```json
{"elements": {"ref": "Post", "nullable": false}, "nullable": false}
```

Definitions:

| GraphQL      | Full                                                            | Minified                                   |
|--------------|-----------------------------------------------------------------|--------------------------------------------|
| object, input object | `metadata: {name}`, `properties`, `optionalProperties`  | `md: {n}`, `p`                             |
| interface    | as an object, plus `metadata.interface: true` and `metadata.implementations: [object type names]` | as an object, plus `md.if: true`, `md.im: [...]` |
| union        | `metadata: {name, union: true}`, `discriminator: "__typename"`, `mapping: {Member: {ref: "Member"}}` | `md: {n, un: true}`, `d`, `mp` |
| enum         | `metadata: {name}`, `enum: [values]`                            | `md: {n}`, `em: [values]`                  |

Root `metadata` (`md`) names the `query`, `mutation` and `subscription` types.

## Changes from 3.x

Both this crate and the TypeScript library 4.0.0 fixed these 3.x bugs:

| Case | 3.x | 4.0.0 and this crate |
|---|---|---|
| `[T!]`, `[[T]]` | item definition left empty (`{}`) | items mapped at every depth |
| `[T]` | items have no `nullable` (in JTD, "not nullable") | items have `nullable: true` / `false` |
| interface and union fields | no type, only `nullable` | `ref`, with interface and union definitions |
| minified enum values | written as `enum` (the types say `em`) | written as `em` |
| root metadata | `query` and `mutation` only | also `subscription` |
| custom scalar resolver / post-processor `type` | the type with one non-null and one list removed (could still be a list) | always the innermost named type |

Differences from the TypeScript library:

- Input is SDL (or an `apollo_compiler::Schema`), not a code-first graphql-js
  schema. SDL is validated; like `buildSchema`, a schema with no query type is
  accepted.
- The post-processor sees a field's arguments and has the last word on them
  (the TypeScript library attaches them after it runs, overwriting any it
  set). Without a post-processor that touches `arguments` the output is the
  same.
- `generate_*_from_types` reports duplicate and missing names instead of
  keeping the last definition of a name and skipping unnamed ones.

## Tests

```sh
cargo test
```

`tests/fixtures/*.json` hold the expected output for `tests/fixtures/*.graphql`.
After a deliberate output change, rewrite them with `BLESS=1 cargo test` and
review the diff.

`scripts/check-against-ts/run.sh [git ref | local checkout]` runs the TypeScript
library over the same schemas with the same options and checks it gives the
same JSON. It needs git, node, npx and network access (it clones the TypeScript
repository unless given a checkout, and installs it with pnpm), so CI does not
run it: run it by hand after a change to the mapping.

## License

MIT
