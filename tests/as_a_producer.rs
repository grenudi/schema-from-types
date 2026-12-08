//! The crate used as a producer uses it: a type deriving JsonSchema, one test holding its committed schema.

/// A declaration, as a producer's data file would hold one.
#[allow(dead_code)]
#[derive(schemars::JsonSchema)]
struct Sample {
    /// Its name.
    name: String,
    /// How many, when known.
    count: Option<u32>,
}

#[test]
fn the_sample_schema_is_fresh_and_draft_07() {
    schema_from_types::hold::<Sample>("schema/sample.schema.json");
    let text = schema_from_types::generate::<Sample>();
    assert!(
        text.contains("\"$schema\": \"http://json-schema.org/draft-07/schema#\""),
        "{text}"
    );
}
