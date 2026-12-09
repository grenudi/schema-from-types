# schema-from-types

A data file's JSON Schema, generated from the Rust types that write it, held fresh by one test, and named on
the file's first line at the producer's release tag - the software-engineering canon's practice
schema-from-the-types, made two lines in a producer. Built on [schemars](https://docs.rs/schemars); it adds only
what schemars leaves to each project: draft-07 by default, the committed file held to the types, and the line
that names it.

## In a producer

```toml
[dependencies]
schemars = "1"

[dev-dependencies]
schema-from-types = { git = "https://github.com/grenudi/schema-from-types", tag = "v0.1.1" }
```

1. `#[derive(Deserialize, schemars::JsonSchema)]` on the type that reads the file.
2. One test:

```rust
#[test]
fn the_schema_is_fresh() {
    schema_from_types::hold::<Declaration>("schema/tables.schema.json");
}
```

The test fails when `schema/tables.schema.json` is not what the types generate; `UPDATE_SCHEMAS=1 cargo test`
rewrites it, to be committed with the change to the types.

Where the producer writes a data file (an `init`, a template), the first line names the schema of the release
that wrote it (put the crate under `[dependencies]` then):

```rust
let url = schema_from_types::raw_url(env!("CARGO_PKG_REPOSITORY"), "tad-v0.10.0", "schema/tables.schema.json");
let text = schema_from_types::named(schema_from_types::Format::Toml, &text, &url)?;
```

| Format | The line |
|---|---|
| TOML | `#:schema URL` (Taplo, Tombi, Even Better TOML) |
| JSON | `"$schema": "URL"`, its first key |
| YAML | `# yaml-language-server: $schema=URL` |
| EDN | `;; #:schema URL` - EDN has no convention; this one is TOML's, behind EDN's comment |

`ideal-agent schemas` (grenudi/ideal-agent) checks every data file names its schema and keeps to it.

## Why not

- **expect-test** `expect_file!`: it compares and rewrites, but its path is bound to the source file that calls
  the macro, so a library cannot hold the file for the caller; and it has no schema or first line.
- **insta**: its snapshots are its own files (`.snap`), not the schema the data names.
- **a project's own test** (rmcp's `UPDATE_SCHEMA`, pathlint's generator binary): the same ten lines in each
  project, each with its own draft and variable; this crate is those lines once.

## Licence

[0BSD](LICENSE).
