//! The OpenAPI versions the generator reads, and the translation of each into
//! the one form the rest of the generator reads.
//!
//! The parser behind the generator, `openapiv3`, reads OpenAPI 3.0. A document
//! of a newer version is translated into its 3.0 form on the untyped tree,
//! before the inspection and the typed parse. The inspection, the lowering, and
//! the emitters then read one form, whatever version the document declares.
//!
//! The translation is exact or it fails. A construct with a 3.0 form becomes
//! that form, so a document generates the same code under either version. A
//! construct without one is rejected with the reason and a remedy, and is never
//! read as something close to it.
//!
//! A version translates into the version before it. Support for the next
//! version is one more module in front of the chain: it rewrites its own
//! constructs and hands the document to the translation of the version before
//! it. The keys a version adds are rows of [`crate::catalogue`] marked with
//! that version, so the walk reaches the objects behind them and an older
//! document that writes them is told which version defines them.

mod v3_1;

use std::fmt;
use std::rc::Rc;

use serde_yaml::Value;

use crate::error::Error;
use crate::error::Result;

/// An OpenAPI minor version the generator reads.
///
/// The order is the release order, so `since <= dialect` asks whether a key
/// that `since` added exists in a document of `dialect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Dialect {
    /// OpenAPI 3.0, which the parser reads as it is written.
    V3_0,
    /// OpenAPI 3.1, whose schemas are JSON Schema 2020-12.
    V3_1,
}

impl Dialect {
    /// Every version the generator reads, oldest first. The version gate and
    /// its message both read this list, so neither names a version of its own.
    pub(crate) const SUPPORTED: [Dialect; 2] = [Dialect::V3_0, Dialect::V3_1];

    /// The version as `openapi:` writes its minor part, such as `3.1`.
    pub(crate) fn minor(self) -> &'static str {
        return match self {
            Dialect::V3_0 => "3.0",
            Dialect::V3_1 => "3.1",
        };
    }

    /// The version that `value` declares in its `openapi:` key.
    ///
    /// The parser behind the generator ignores that key, so without this check
    /// it reads whatever subset of an unsupported document happens to match a
    /// supported version, and reports nothing. A document that generates in
    /// part and fails in part is worse than one that fails at once, because the
    /// part that generates looks correct.
    ///
    /// The check reads the untyped tree, before the typed parse. A construct
    /// that only a newer version defines fails that parse with a message about
    /// a YAML shape and not about a version.
    ///
    /// A document that declares no `openapi:` key, or declares it as a
    /// non-string, reads as 3.0 here. The typed parse then reports the key with
    /// a message that points at a line.
    pub(crate) fn of(document: &str, value: &Value) -> Result<Self> {
        let Some(version) = value.get("openapi").and_then(Value::as_str) else {
            return Ok(Dialect::V3_0);
        };
        let version = version.trim();
        // A patch part is optional in practice, so `3.1` and `3.1.1` both
        // match. The dot guards against a future `3.10` reading as `3.1`.
        let declared = Self::SUPPORTED.into_iter().find(|dialect| {
            let minor = dialect.minor();
            return version == minor
                || version
                    .strip_prefix(minor)
                    .is_some_and(|rest| return rest.starts_with('.'));
        });
        if let Some(dialect) = declared {
            return Ok(dialect);
        }
        let reads = Self::SUPPORTED
            .iter()
            .map(|dialect| return format!("{}.x", dialect.minor()))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::UnsupportedSpecVersion {
            document: document.to_owned(),
            version: version.to_owned(),
            hint: format!("The generator reads OpenAPI {reads} only."),
        });
    }

    /// Translate `value`, a document of this version, into its OpenAPI 3.0
    /// form in place, and give back where the translation moved what the
    /// document wrote.
    ///
    /// Every construct that has no 3.0 form is reported together, with the
    /// document and the pointer to each. The pointers name the document as it
    /// is written: a translation reports a node before it reshapes the node
    /// around it, and the inspection after it reports through the [`Moves`].
    ///
    /// A translation reads the documents a `$ref` names through `documents`,
    /// as they are written, to learn what the schemas there admit.
    pub(crate) fn translate(self, document: &str, value: &mut Value, documents: &dyn Documents) -> Result<Moves> {
        return match self {
            Dialect::V3_0 => Ok(Moves::new()),
            Dialect::V3_1 => v3_1::translate(document, value, documents),
        };
    }
}

/// The documents a `$ref` names, as they are written.
pub(crate) trait Documents {
    /// The document in `file`, named as a `$ref` names it, or `None` when it
    /// cannot be read or parsed.
    fn written(&self, file: &str) -> Option<Rc<Value>>;
}

/// Where a translation moved the nodes a document wrote.
///
/// A translation reshapes a node by moving the nodes inside it: it drops the
/// `null` members of a union, renames a union of one member to an `allOf`, or
/// moves a `$ref` into an `allOf`. Each reshape is one step, a list of the
/// pointers it moved nodes to, each beside the pointer the node had before.
/// The steps are recorded inside out, the reshape of a node after those of
/// the nodes inside it, so the last step names pointers of the translated
/// document and the first names pointers the document wrote.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    steps: Vec<Vec<(String, String)>>,
}

impl Moves {
    /// No moves, as for a document that needs no translation.
    pub(crate) const fn new() -> Self {
        return Self { steps: Vec::new() };
    }

    /// Record one reshape: each pair is the pointer a node moved to and the
    /// pointer it had before.
    pub(crate) fn record(&mut self, step: Vec<(String, String)>) {
        if !step.is_empty() {
            self.steps.push(step);
        }
    }

    /// The pointer the document wrote for the node now at `path`.
    pub(crate) fn written(&self, path: &str) -> String {
        let mut path = path.to_owned();
        for step in self.steps.iter().rev() {
            let moved = step.iter().find_map(|(to, from)| {
                return path
                    .strip_prefix(to.as_str())
                    .filter(|rest| return rest.is_empty() || rest.starts_with('/'))
                    .map(|rest| return format!("{from}{rest}"));
            });
            if let Some(moved) = moved {
                path = moved;
            }
        }
        return path;
    }
}

impl fmt::Display for Dialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        return f.write_str(self.minor());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pointer is moved back through each reshape, the outermost first, and
    /// a pointer that no reshape moved is the one the document wrote.
    #[test]
    fn moves_give_back_the_pointer_the_document_wrote() {
        let mut moves = Moves::new();
        // `/S/anyOf/1` wrapped its `$ref`, moving its `allOf` up one place.
        moves.record(vec![
            ("/S/anyOf/1/allOf/0".to_owned(), "/S/anyOf/1".to_owned()),
            ("/S/anyOf/1/allOf/1".to_owned(), "/S/anyOf/1/allOf/0".to_owned()),
        ]);
        // `/S` then dropped its `null` member and became an `allOf`.
        moves.record(vec![("/S/allOf/0".to_owned(), "/S/anyOf/1".to_owned())]);
        assert_eq!(moves.written("/S/allOf/0/allOf/1/type"), "/S/anyOf/1/allOf/0/type");
        assert_eq!(moves.written("/S/allOf/0/allOf/0/$ref"), "/S/anyOf/1/$ref");
        assert_eq!(moves.written("/S/allOf/0x"), "/S/allOf/0x");
        assert_eq!(moves.written("/T/allOf/0"), "/T/allOf/0");
    }

    fn declared(version: &str) -> Result<Dialect> {
        let value: Value = serde_yaml::from_str(&format!("openapi: '{version}'")).expect("parse YAML");
        return Dialect::of("spec.yaml", &value);
    }

    #[test]
    fn a_patch_release_of_a_supported_minor_reads_as_that_minor() {
        for (version, dialect) in [
            ("3.0", Dialect::V3_0),
            ("3.0.3", Dialect::V3_0),
            (" 3.0.0 ", Dialect::V3_0),
            ("3.1", Dialect::V3_1),
            ("3.1.0", Dialect::V3_1),
            ("3.1.1", Dialect::V3_1),
        ] {
            assert_eq!(declared(version).expect(version), dialect, "{version}");
        }
    }

    #[test]
    fn another_version_is_rejected_with_the_versions_the_generator_reads() {
        for version in ["3.2.0", "3.10.0", "3.00", "2.0", "4.0.0", "3"] {
            match declared(version) {
                Err(Error::UnsupportedSpecVersion { hint, .. }) => {
                    assert_eq!(hint, "The generator reads OpenAPI 3.0.x, 3.1.x only.", "{version}");
                }
                other => panic!("`{version}` must be rejected, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_document_without_a_string_version_reads_as_3_0() {
        for yaml in ["info: {}", "openapi: 3.1", "[]"] {
            let value: Value = serde_yaml::from_str(yaml).expect("parse YAML");
            assert_eq!(Dialect::of("spec.yaml", &value).expect(yaml), Dialect::V3_0, "{yaml}");
        }
    }
}
