//! A data file's JSON Schema, generated from the Rust types that write it, held fresh by one test, and named on
//! the file's first line at the producer's tag (the software-engineering canon's practice schema-from-the-types).
//!
//! In a producer, two lines: derive [`schemars::JsonSchema`] beside `Deserialize` on the type, and one test:
//!
//! ```no_run
//! # #[derive(schemars::JsonSchema)] struct Declaration;
//! #[test]
//! fn the_schema_is_fresh() {
//!     schema_from_types::hold::<Declaration>("schema/tables.schema.json");
//! }
//! ```
//!
//! [`hold`] generates the schema (draft-07, the draft editors' TOML and YAML servers read), compares it with the
//! committed file and fails with how to renew it; `UPDATE_SCHEMAS=1 cargo test` rewrites it. Where the producer
//! writes a data file, [`named`] puts the line that names the schema first - TOML `#:schema URL`, JSON a first
//! key `$schema`, YAML `# yaml-language-server: $schema=URL`, EDN `;; #:schema URL` - with the URL from
//! [`raw_url`], raw GitHub at the producer's release tag, so that a file names the schema of the release that
//! wrote it.

use schemars::generate::SchemaSettings;
use schemars::JsonSchema;
use std::fmt;
use std::path::{Path, PathBuf};

/// The environment variable that makes [`hold`] rewrite the committed schema instead of failing.
pub const UPDATE: &str = "UPDATE_SCHEMAS";

/// The schema of `T`, draft-07, as the committed file holds it: pretty JSON ending in a newline.
pub fn generate<T: JsonSchema + ?Sized>() -> String {
    let schema = SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<T>();
    let mut text = serde_json::to_string_pretty(&schema).expect("a schema is JSON");
    text.push('\n');
    text
}

/// Hold the committed schema at `path` (relative to the package, CARGO_MANIFEST_DIR) to the type `T`: panics
/// when it is missing or differs, saying how to renew it; with `UPDATE_SCHEMAS=1` writes it instead. Call it from
/// a test.
pub fn hold<T: JsonSchema + ?Sized>(path: &str) {
    let file = in_package(path);
    if let Err(why) = hold_at(&file, &generate::<T>(), update_asked()) {
        panic!("{why}");
    }
}

fn update_asked() -> bool {
    std::env::var(UPDATE).is_ok_and(|v| v == "1")
}

fn in_package(path: &str) -> PathBuf {
    let root = std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(PathBuf::new, PathBuf::from);
    root.join(path)
}

/// The check behind [`hold`], on a file and a schema's text.
fn hold_at(file: &Path, fresh: &str, update: bool) -> Result<(), String> {
    let committed = std::fs::read_to_string(file).ok();
    if committed.as_deref() == Some(fresh) {
        return Ok(());
    }
    if update {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        return std::fs::write(file, fresh).map_err(|e| format!("{}: {e}", file.display()));
    }
    let state = if committed.is_some() {
        "is not the schema its types generate"
    } else {
        "is not there"
    };
    Err(format!(
        "{} {state}: renew it with `{UPDATE}=1 cargo test` and commit it (the software-engineering canon's \
         practice schema-from-the-types)",
        file.display()
    ))
}

/// A data format whose files name their schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Toml,
    Json,
    Yaml,
    Edn,
}

impl Format {
    /// The format of a file, by its extension.
    pub fn of(path: &str) -> Option<Format> {
        match path.rsplit_once('.')?.1 {
            "toml" => Some(Format::Toml),
            "json" => Some(Format::Json),
            "yaml" | "yml" => Some(Format::Yaml),
            "edn" => Some(Format::Edn),
            _ => None,
        }
    }

    /// The comment line that names the schema, for the line-comment formats.
    fn comment_line(self, url: &str) -> Option<String> {
        match self {
            Format::Toml => Some(format!("#:schema {url}")),
            Format::Yaml => Some(format!("# yaml-language-server: $schema={url}")),
            Format::Edn => Some(format!(";; #:schema {url}")),
            Format::Json => None,
        }
    }

    /// Whether a line is this format's schema line, whatever URL it names.
    fn is_schema_line(self, line: &str) -> bool {
        let l = line.trim();
        match self {
            Format::Toml => l.starts_with("#:schema"),
            Format::Yaml => {
                l.starts_with('#')
                    && l.trim_start_matches('#')
                        .trim()
                        .starts_with("yaml-language-server:")
            }
            Format::Edn => {
                l.starts_with(';') && l.trim_start_matches(';').trim().starts_with("#:schema")
            }
            Format::Json => false,
        }
    }
}

/// Raw GitHub's URL of `path` in `repository` at `tag`. `repository` is OWNER/REPO or its GitHub URL, as
/// `env!("CARGO_PKG_REPOSITORY")` gives it.
pub fn raw_url(repository: &str, tag: &str, path: &str) -> String {
    let repo = repository
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_start_matches("https://github.com/")
        .trim_start_matches("http://github.com/");
    format!(
        "https://raw.githubusercontent.com/{repo}/{tag}/{}",
        path.trim_start_matches('/')
    )
}

/// What [`named`] cannot do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A JSON file that is not an object has no place for `$schema`.
    NotAnObject,
    /// The JSON could not be read.
    Json(String),
    /// `$schema` is there, but not as the object's first key: it is not moved, for the rest is kept as written.
    SchemaNotFirst,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAnObject => write!(
                f,
                "a JSON file names its schema by a key: it must be an object"
            ),
            Error::Json(e) => write!(f, "not JSON: {e}"),
            Error::SchemaNotFirst => write!(
                f,
                "$schema is there, but not as the first key: move it first, then name it again"
            ),
        }
    }
}

impl std::error::Error for Error {}

const BOM: char = '\u{feff}';

/// The file's text with the line naming the schema at `url` first: schema lines leading the file are
/// replaced; the rest of the text is kept as it is, its line endings (LF or CRLF) and a byte-order mark
/// included. Naming a file twice gives the same text.
pub fn named(format: Format, text: &str, url: &str) -> Result<String, Error> {
    let (bom, text) = match text.strip_prefix(BOM) {
        Some(rest) => (BOM.to_string(), rest),
        None => (String::new(), text),
    };
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let named = match format.comment_line(url) {
        Some(line) => {
            let rest = text
                .split_inclusive('\n')
                .skip_while(|l| format.is_schema_line(l))
                .collect::<String>();
            format!("{line}{nl}{rest}")
        }
        None => json_named(text, url, nl)?,
    };
    Ok(format!("{bom}{named}"))
}

/// JSON: `$schema` as the object's first key, set to the URL; the other keys and their text kept.
fn json_named(text: &str, url: &str, nl: &str) -> Result<String, Error> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| Error::Json(e.to_string()))?;
    let object = value.as_object().ok_or(Error::NotAnObject)?;
    let open = text.find('{').ok_or(Error::NotAnObject)?;
    let quoted = serde_json::to_string(url).expect("a string is JSON");
    let body = &text[open + 1..];
    let body = if object.contains_key("$schema") {
        without_first_schema_key(body).ok_or(Error::SchemaNotFirst)?
    } else {
        body.to_string()
    };
    let indent = body
        .lines()
        .nth(1)
        .map(|l| &l[..l.len() - l.trim_start().len()])
        .filter(|i| !i.is_empty())
        .unwrap_or("  ")
        .to_string();
    let empty = object.len() == usize::from(object.contains_key("$schema"));
    let sep = if empty { "" } else { "," };
    Ok(format!(
        "{}{{{nl}{indent}\"$schema\": {quoted}{sep}{}",
        &text[..open],
        if empty {
            format!("{nl}{}", body.trim_start())
        } else if body.starts_with('\n') || body.starts_with("\r\n") {
            body
        } else {
            format!("{nl}{indent}{}", body.trim_start())
        }
    ))
}

/// The object's body with a first key `$schema` and its value taken out; None when `$schema` is not first.
fn without_first_schema_key(body: &str) -> Option<String> {
    let start = body.len() - body.trim_start().len();
    let after_key = body[start..].strip_prefix("\"$schema\"")?;
    let after_colon = after_key.trim_start().strip_prefix(':')?.trim_start();
    let mut de = serde_json::Deserializer::from_str(after_colon).into_iter::<serde_json::Value>();
    de.next()?.ok()?;
    let rest = after_colon[de.byte_offset()..].trim_start();
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    Some(format!("{}{}", &body[..start], rest.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://raw.githubusercontent.com/o/r/v1.0.0/schema/x.schema.json";

    #[test]
    fn hold_passes_a_fresh_file_fails_a_stale_one_and_writes_on_update() {
        let dir = std::env::temp_dir().join(format!("schema-from-types-{}", std::process::id()));
        let file = dir.join("s/x.schema.json");
        let _ = std::fs::remove_dir_all(&dir);
        let missing = hold_at(&file, "{}\n", false).unwrap_err();
        assert!(
            missing.contains("is not there") && missing.contains("UPDATE_SCHEMAS=1 cargo test"),
            "{missing}"
        );
        hold_at(&file, "{}\n", true).unwrap();
        assert_eq!(hold_at(&file, "{}\n", false), Ok(()));
        let stale = hold_at(&file, "{\"a\":1}\n", false).unwrap_err();
        assert!(
            stale.contains("is not the schema its types generate"),
            "{stale}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn raw_url_takes_the_cargo_repository_or_owner_repo() {
        let want = "https://raw.githubusercontent.com/creation-guidelines/tad-engine/tad-v0.10.0/schema/tables.schema.json";
        for repo in [
            "https://github.com/creation-guidelines/tad-engine",
            "https://github.com/creation-guidelines/tad-engine.git",
            "creation-guidelines/tad-engine",
        ] {
            assert_eq!(
                raw_url(repo, "tad-v0.10.0", "schema/tables.schema.json"),
                want,
                "{repo}"
            );
        }
    }

    #[test]
    fn each_comment_format_gets_its_line_first_and_replaces_an_old_one() {
        let cases = [
            (Format::Toml, "a = 1\n", format!("#:schema {URL}\na = 1\n")),
            (
                Format::Toml,
                "#:schema old\na = 1\n",
                format!("#:schema {URL}\na = 1\n"),
            ),
            (
                Format::Yaml,
                "a: 1\n",
                format!("# yaml-language-server: $schema={URL}\na: 1\n"),
            ),
            (
                Format::Edn,
                ";; #:schema old\n{:a 1}\n",
                format!(";; #:schema {URL}\n{{:a 1}}\n"),
            ),
        ];
        for (format, text, want) in cases {
            assert_eq!(named(format, text, URL).unwrap(), want, "{format:?}");
        }
    }

    #[test]
    fn json_gets_schema_as_its_first_key_and_keeps_the_rest() {
        assert_eq!(
            named(Format::Json, "{\n  \"a\": 1\n}\n", URL).unwrap(),
            format!("{{\n  \"$schema\": \"{URL}\",\n  \"a\": 1\n}}\n")
        );
        assert_eq!(
            named(
                Format::Json,
                "{\n  \"$schema\": \"old\",\n  \"a\": 1\n}\n",
                URL
            )
            .unwrap(),
            format!("{{\n  \"$schema\": \"{URL}\",\n  \"a\": 1\n}}\n")
        );
        assert_eq!(
            named(Format::Json, "{}", URL).unwrap(),
            format!("{{\n  \"$schema\": \"{URL}\"\n}}")
        );
        assert_eq!(named(Format::Json, "[1]", URL), Err(Error::NotAnObject));
        assert_eq!(
            named(Format::Json, "{\"a\": 1, \"$schema\": \"old\"}", URL),
            Err(Error::SchemaNotFirst)
        );
    }

    // the cases a review of 0.1.0 found (2026-12-08): CRLF, a byte-order mark, a YAML key that is not a
    // comment, and naming twice
    #[test]
    fn line_endings_and_a_bom_are_kept_and_naming_twice_changes_nothing() {
        assert_eq!(
            named(Format::Toml, "a = 1\r\n", URL).unwrap(),
            format!("#:schema {URL}\r\na = 1\r\n")
        );
        assert_eq!(
            named(Format::Json, "{\r\n  \"a\": 1\r\n}\r\n", URL).unwrap(),
            format!("{{\r\n  \"$schema\": \"{URL}\",\r\n  \"a\": 1\r\n}}\r\n")
        );
        assert_eq!(
            named(Format::Toml, "\u{feff}a = 1\n", URL).unwrap(),
            format!("\u{feff}#:schema {URL}\na = 1\n")
        );
        assert_eq!(
            named(Format::Yaml, "yaml-language-server: x\n", URL).unwrap(),
            format!("# yaml-language-server: $schema={URL}\nyaml-language-server: x\n")
        );
        for (format, text) in [
            (Format::Toml, "a = 1\n"),
            (Format::Json, "{\n  \"a\": {\"b\": 1}\n}\n"),
            (Format::Yaml, "a: 1\n"),
            (Format::Edn, "{:a 1}\n"),
        ] {
            let once = named(format, text, URL).unwrap();
            assert_eq!(named(format, &once, URL).unwrap(), once, "{format:?}");
        }
    }

    #[test]
    fn a_format_is_known_by_its_extension() {
        assert_eq!(Format::of("tables.toml"), Some(Format::Toml));
        assert_eq!(Format::of("a/b.yml"), Some(Format::Yaml));
        assert_eq!(Format::of("x.edn"), Some(Format::Edn));
        assert_eq!(Format::of("README.md"), None);
    }
}
