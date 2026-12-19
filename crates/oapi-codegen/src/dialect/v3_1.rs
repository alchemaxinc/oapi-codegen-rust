//! The translation of an OpenAPI 3.1 document into its OpenAPI 3.0 form.
//!
//! OpenAPI 3.1 differs from 3.0 in its schemas, which are JSON Schema
//! 2020-12, and in a few document rules. Each rule below either rewrites a
//! construct as the 3.0 construct that means the same, or rejects it:
//!
//! | 3.1                                      | 3.0                                   |
//! | ---------------------------------------- | ------------------------------------- |
//! | `type: [T, "null"]`                      | `type: T`, `nullable: true`           |
//! | `oneOf`/`anyOf` with a `type: "null"` member | the other members, `nullable: true`; one member left takes the union's place |
//! | `const: v`                               | `enum: [v]`                           |
//! | `exclusiveMinimum: n`                    | `minimum: n`, `exclusiveMinimum: true` |
//! | `$ref` beside keywords                   | `allOf: [{$ref}]` beside the keywords |
//! | a `true` schema                          | `{}`                                  |
//! | `contentEncoding: base64`                | `format: byte`                        |
//! | non-JSON `contentMediaType`, no `type`   | `type: string`, `format: binary`      |
//! | `text/` `contentMediaType`, no `type`    | `type: string`                        |
//! | no `paths`, an operation with no `responses` | `paths: {}`, `responses: {}`      |
//!
//! 3.1 removed `nullable` and the boolean `exclusiveMinimum` and
//! `exclusiveMaximum`. A JSON Schema validator ignores the first and rejects
//! the second, so a document that keeps either reads differently under 3.1
//! than its author meant, and the translation rejects it rather than guess.
//!
//! A union admits `null` only where 3.1 lets it through, and a translation
//! rewrites a node after the nodes inside it, so each rejection names the
//! pointer the document wrote and a reshape records what it moved.
//!
//! A construct with no 3.0 form is rejected here when the translation finds
//! it, such as a schema of two types. A keyword that 3.0 lacks and the
//! generator does not read is left in place, and the inspection reports it
//! from its row in [`crate::catalogue`].

use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use serde_yaml::Mapping;
use serde_yaml::Value;

use crate::catalogue;
use crate::catalogue::Context;
use crate::catalogue::Handling;
use crate::catalogue::Slot;
use crate::catalogue::Step;
use crate::catalogue::Traversal;
use crate::diagnostic::pointer;
use crate::dialect::Dialect;
use crate::dialect::Documents;
use crate::dialect::Moves;
use crate::error::Error;
use crate::error::Result;
use crate::lower::validate::Diagnostics;

/// The OpenAPI base dialect, which names each of its releases below this
/// prefix: `base` for the current one, and the date of an earlier one.
const OAS_DIALECT: &str = "https://spec.openapis.org/oas/3.1/dialect/";

/// Plain JSON Schema 2020-12, of which the OpenAPI base dialect only adds
/// annotations.
const JSON_SCHEMA_DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// The extensions that name the values of an `enum`, one name for each value
/// at the same position.
const ENUM_NAMES: [&str; 2] = ["x-enum-varnames", "x-enumNames"];

/// The keywords that shape an object. Written beside a `$ref`, they become a
/// member of the `allOf` that holds the `$ref`, as 3.0 writes an object that
/// extends another.
const OBJECT_SHAPE: [&str; 6] = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "minProperties",
    "maxProperties",
];

/// The type name that admits only `null`.
const NULL: &str = "null";

/// The keys a schema that admits only `null` may write beside its type and
/// still read as the null member of a nullable union.
const NULL_MEMBER_ANNOTATIONS: [&str; 4] = ["description", "title", "$comment", "examples"];

/// The schema keys that the generator reads to describe a value, and that
/// constrain nothing a validator checks.
const DESCRIPTIONS: [&str; 7] = [
    "description",
    "title",
    "deprecated",
    "readOnly",
    "writeOnly",
    "example",
    "externalDocs",
];

/// The schema keys that each check the value alone: none reads the keys
/// beside it, and none is read by them. The member of a union may join a
/// schema that writes these, so long as the two write none of them both.
const ALONE: [&str; 15] = [
    "format",
    "maxLength",
    "minLength",
    "pattern",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "maxItems",
    "minItems",
    "uniqueItems",
    "maxProperties",
    "minProperties",
    "required",
];

/// 2^53, from which on a float no longer holds every integer.
const EXACT_FLOAT: f64 = 9_007_199_254_740_992.0;

/// The keys of [`DESCRIPTIONS`] that only document: where two schemas that
/// apply to one value both write one, either reads as well as the other.
const DOCUMENTATION: [&str; 4] = ["description", "title", "example", "externalDocs"];

/// The keys beside a non-schema `$ref` that 3.1 defines. Each overrides the
/// documentation of the referenced component, and the generator emits no
/// documentation of a referenced parameter, body, or response.
const REFERENCE_ANNOTATIONS: [&str; 2] = ["summary", "description"];

/// The kind of HTTP security scheme that 3.1 adds and the generator cannot
/// check.
const MUTUAL_TLS: &str = "mutualTLS";

/// The extension prefix whose keys the generator ignores.
const GO_EXTENSION: &str = "x-go-";

/// Translate `value`, an OpenAPI 3.1 document, into its 3.0 form in place,
/// and give back where the translation moved what the document wrote.
///
/// A node is rewritten when the walk leaves it, after the nodes inside it, so
/// each rejection names the pointer the document wrote, and a reshape moves
/// nodes that are already in their 3.0 form.
pub(crate) fn translate(document: &str, value: &mut Value, documents: &dyn Documents) -> Result<Moves> {
    let mut translation = Translation {
        document,
        problems: Diagnostics::new(),
        replaced: Vec::new(),
        moves: Moves::new(),
        null_members: HashSet::new(),
        nulls: Nulls {
            written: Rc::new(value.clone()),
            documents,
            known: HashMap::new(),
            resolving: HashSet::new(),
            cut: false,
            deep: false,
            legacy: HashMap::new(),
        },
    };
    catalogue::walk_mut(value, Dialect::V3_1, &mut |step, slot, node| match step {
        Step::Enter => translation.enter(slot, node),
        Step::Leave => translation.visit(slot, node),
    });
    translation.problems.into_result()?;
    return Ok(translation.moves);
}

/// The state of one translation: what it found that has no 3.0 form, and
/// where a custom type replaces the schema.
struct Translation<'a> {
    document: &'a str,
    problems: Diagnostics,
    /// The paths of the schemas that generate no Rust type of their own: a
    /// schema that carries `x-rust-type`, which reads everything at and below
    /// it, and a schema under a keyword the generator does not read, such as
    /// `contains` or `contentSchema`. A construct there with no 3.0 form
    /// generates nothing, so it is dropped rather than rejected.
    replaced: Vec<String>,
    /// Where the reshapes so far moved the nodes the document wrote.
    moves: Moves,
    /// The paths of the `null` members of each `oneOf` and `anyOf`. The
    /// union reads them, so they are left as written until it drops them.
    null_members: HashSet<String>,
    /// What `null` validates against.
    nulls: Nulls<'a>,
}

impl Translation<'_> {
    fn reject(&mut self, path: &str, reason: impl Into<String>, hint: impl Into<String>) {
        self.problems.push(Error::UnsupportedConstruct {
            document: self.document.to_owned(),
            path: path.to_owned(),
            reason: reason.into(),
            hint: hint.into(),
        });
    }

    /// Reject the schema at `path` when a chain of `$ref`s too long to follow
    /// cut short whether `null` validates against it, and report whether it
    /// did.
    fn too_deep(&mut self, path: &str) -> bool {
        if !std::mem::take(&mut self.nulls.deep) {
            return false;
        }
        self.reject(
            path,
            format!(
                "whether `null` validates here depends on a chain of more than {} `$ref`s, which the translation does not follow",
                crate::loader::MAX_REF_DEPTH
            ),
            "Shorten the chain of `$ref`s, or write the `null` this schema admits beside it.",
        );
        return true;
    }

    /// Read what a schema says about the nodes inside it, before the walk
    /// enters them.
    fn enter(&mut self, slot: Slot<'_>, node: &mut Value) {
        if !slot.context.is_schema() {
            return;
        }
        let Some(mapping) = node.as_mapping_mut() else {
            return;
        };
        if mapping.contains_key("x-rust-type") {
            self.replaced.push(slot.path.to_owned());
        }
        for key in mapping.keys().filter_map(Value::as_str) {
            let unread = catalogue::field(slot.context, Dialect::V3_1, key).is_some_and(|field| {
                return !matches!(field.traversal, Traversal::Literal) && !matches!(field.handling, Handling::Read);
            });
            if unread {
                self.replaced.push(pointer(slot.path, key));
            }
        }
        // `not: false` admits every value, so it constrains nothing.
        if mapping.get("not") == Some(&Value::Bool(false)) {
            mapping.remove("not");
        }
        for key in ["oneOf", "anyOf"] {
            let Some(members) = mapping.get(key).and_then(Value::as_sequence) else {
                continue;
            };
            let union = pointer(slot.path, key);
            for (index, member) in members.iter().enumerate() {
                if is_null_member(member) {
                    self.null_members.insert(pointer(&union, &index.to_string()));
                }
            }
        }
    }

    fn visit(&mut self, slot: Slot<'_>, node: &mut Value) {
        if slot.context.is_schema() {
            self.schema(slot, node);
            return;
        }
        let Some(mapping) = node.as_mapping_mut() else {
            return;
        };
        if slot.context.references() && slot.context != Context::PathItem && mapping.contains_key("$ref") {
            for key in REFERENCE_ANNOTATIONS {
                mapping.remove(key);
            }
            return;
        }
        match slot.context {
            Context::Document => self.document_root(slot.path, mapping),
            Context::Operation => {
                // 3.1 makes `responses` optional. The lowering then reports an
                // operation that declares none, as it does for an empty map.
                if !mapping.contains_key("responses") {
                    mapping.insert(Value::from("responses"), Value::Mapping(Mapping::new()));
                }
            }
            Context::SecurityScheme if mapping.get("type").and_then(Value::as_str) == Some(MUTUAL_TLS) => {
                self.reject(
                    &pointer(slot.path, "type"),
                    "a `mutualTLS` security scheme is checked by the TLS layer, and the generated code has no hook for it",
                    "Remove the scheme and the requirements that name it, and check client certificates in the server's TLS setup.",
                );
            }
            _ => {}
        }
    }

    fn document_root(&mut self, path: &str, mapping: &mut Mapping) {
        // 3.1 makes `paths` optional, so a document of components alone, or of
        // webhooks alone, declares none.
        if !mapping.contains_key("paths") {
            mapping.insert(Value::from("paths"), Value::Mapping(Mapping::new()));
        }
        if let Some(declared) = mapping.remove("jsonSchemaDialect") {
            self.schema_dialect(&pointer(path, "jsonSchemaDialect"), &declared);
        }
    }

    /// Reject a schema dialect other than the one every 3.1 schema defaults
    /// to. Another dialect defines other keywords, which the generator would
    /// read as the 3.1 keywords of the same name.
    fn schema_dialect(&mut self, path: &str, declared: &Value) {
        let accepted = declared.as_str().is_some_and(|uri| {
            let uri = uri.trim_end_matches('#');
            let release = uri.strip_prefix(OAS_DIALECT).is_some_and(|release| {
                return release == "base" || is_date(release);
            });
            return uri == JSON_SCHEMA_DIALECT || release;
        });
        if !accepted {
            self.reject(
                path,
                "the document declares a JSON Schema dialect other than the OpenAPI 3.1 base dialect",
                "Remove the key, or set it to `https://spec.openapis.org/oas/3.1/dialect/base`. The generator reads that dialect only.",
            );
        }
    }

    fn is_replaced(&self, path: &str) -> bool {
        return self.replaced.iter().any(|root| {
            return path
                .strip_prefix(root.as_str())
                .is_some_and(|rest| return rest.is_empty() || rest.starts_with('/'));
        });
    }

    fn schema(&mut self, slot: Slot<'_>, node: &mut Value) {
        let path = slot.path;
        if self.null_members.contains(path) {
            return;
        }
        if let Value::Bool(admits) = node {
            // `additionalProperties` reads a boolean in 3.0 too, and means
            // the same by it.
            if slot.boolean {
                return;
            }
            if *admits || self.is_replaced(path) {
                *node = Value::Mapping(Mapping::new());
                return;
            }
            self.reject(
                path,
                "a `false` schema admits no value, so it has no Rust type",
                "Remove the property or member that holds it.",
            );
            return;
        }
        let Some(mapping) = node.as_mapping_mut() else {
            return;
        };
        let replaced = self.is_replaced(path);
        self.removed_keywords(path, mapping);
        if let Some(declared) = mapping.remove("$schema") {
            self.schema_dialect(&pointer(path, "$schema"), &declared);
        }
        let wrapped = self.wrap_reference(path, mapping);
        self.types(path, mapping, replaced);
        self.constant(path, mapping, replaced);
        // Before the union: a member that joins the schema keeps the `enum`
        // that its own translation already settled.
        exclude_null(mapping);
        self.null_members(path, mapping, replaced);
        for inexact in exclusive_bounds(mapping) {
            self.reject(
                &pointer(path, inexact),
                "an integer past a bound written with a fraction at or past 2^53 has no exact next integer, since the number read is rounded to a float",
                format!("Write the bound as an integer, such as `{inexact}: 9007199254740993`, which is read exactly."),
            );
        }
        content(mapping);
        if wrapped {
            self.extend_reference(path, mapping);
        }
    }

    /// Reject the 3.0 keywords that 3.1 removed, where they change the value.
    /// A `false` changes nothing under either version, so it is dropped.
    fn removed_keywords(&mut self, path: &str, mapping: &mut Mapping) {
        if let Some(nullable) = mapping.get("nullable") {
            if nullable.as_bool() == Some(false) {
                mapping.remove("nullable");
            } else {
                self.reject(
                    &pointer(path, "nullable"),
                    "OpenAPI 3.1 removed `nullable`, and a 3.1 validator ignores it, so the value it marks does not admit null",
                    "Write `type: [<type>, \"null\"]`, or add a `type: \"null\"` member to the `oneOf` or `anyOf`.",
                );
            }
        }
        for (exclusive, inclusive) in [("exclusiveMinimum", "minimum"), ("exclusiveMaximum", "maximum")] {
            let Some(flag) = mapping.get(exclusive).and_then(Value::as_bool) else {
                continue;
            };
            if flag {
                self.reject(
                    &pointer(path, exclusive),
                    format!("in OpenAPI 3.1, `{exclusive}` is the bound itself and not a flag on `{inclusive}`"),
                    format!("Replace `{inclusive}: <n>` and `{exclusive}: true` with `{exclusive}: <n>`."),
                );
            } else {
                mapping.remove(exclusive);
            }
        }
    }

    /// Rewrite a list of types as one type plus `nullable`. The schema is
    /// nullable when `null` is one of its types and passes the rest of what
    /// the document writes for it, such as an `allOf` beside the types.
    fn types(&mut self, path: &str, mapping: &mut Mapping, replaced: bool) {
        let Some(declared) = mapping.get("type") else {
            return;
        };
        let names: Vec<String> = match declared {
            Value::String(name) => vec![name.clone()],
            Value::Sequence(names) => {
                let Some(names) = names
                    .iter()
                    .map(|name| return name.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                else {
                    self.reject(
                        &pointer(path, "type"),
                        "a list of types must hold type names",
                        "Write each type as a string, such as `type: [string, \"null\"]`.",
                    );
                    return;
                };
                names
            }
            _ => return,
        };
        let written = Rc::clone(&self.nulls.written);
        let nullable = names.iter().any(|name| return name == NULL)
            && resolve(&written, path).is_none_or(|schema| return self.nulls.admits("", schema));
        if self.too_deep(&pointer(path, "type")) {
            return;
        }
        let mut others: Vec<String> = Vec::new();
        for name in names {
            if name != NULL && !others.contains(&name) {
                others.push(name);
            }
        }
        match others.as_slice() {
            [] if replaced => {
                mapping.remove("type");
            }
            [] => self.reject_null_only(&pointer(path, "type")),
            [one] => {
                let one = Value::from(one.as_str());
                mapping.insert(Value::from("type"), one);
                if nullable {
                    mapping.insert(Value::from("nullable"), Value::Bool(true));
                }
            }
            // The custom type reads each type, and the schema still says
            // whether the value may be null.
            _ if replaced => {
                mapping.remove("type");
                if nullable {
                    mapping.insert(Value::from("nullable"), Value::Bool(true));
                }
            }
            several => {
                let listed = several
                    .iter()
                    .map(|name| return format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.reject(
                    &pointer(path, "type"),
                    format!("a schema of the types {listed} has no single Rust type"),
                    "Write a `oneOf` with one member for each type, or give the schema an `x-rust-type`.",
                );
            }
        }
    }

    fn reject_null_only(&mut self, path: &str) {
        self.reject(
            path,
            "a schema that admits only `null` has no Rust type",
            "Make the property optional, or write `type: [<type>, \"null\"]` for a value that may be null.",
        );
    }

    /// Rewrite the `null` members of a `oneOf` or `anyOf` as `nullable`.
    ///
    /// The schema admits `null` when a `null` member does and the keywords
    /// beside the union let `null` through: a `type` that is not nullable, an
    /// `enum` without `null`, or an `allOf` member that is not nullable keeps
    /// it out. A `oneOf` admits a value that exactly one member admits, so a
    /// second member that admits `null` keeps it out too. One member left is
    /// the value that may be null: it takes the place of the union when the
    /// schema says nothing else about the value, joins an `allOf` beside the
    /// union, and is otherwise the one member of an `allOf`, as 3.0 writes a
    /// nullable composition. Two or more stay a union.
    fn null_members(&mut self, path: &str, mapping: &mut Mapping, replaced: bool) {
        for key in ["oneOf", "anyOf"] {
            let Some(Value::Sequence(members)) = mapping.get_mut(key) else {
                continue;
            };
            if !members.iter().any(is_null_member) {
                continue;
            }
            // The members that admit `null`, read as the document writes
            // them: a translated member may say `nullable` where a keyword
            // beside it still keeps `null` out. The walk rewrites a node only
            // when it leaves it, so this schema still sits where the document
            // writes it.
            let union = pointer(path, key);
            let written = Rc::clone(&self.nulls.written);
            let mut nulls: usize = 0;
            let mut kept: Vec<usize> = Vec::new();
            for (index, member) in std::mem::take(members).into_iter().enumerate() {
                let null_member = is_null_member(&member);
                let admits = match resolve(&written, &pointer(&union, &index.to_string())) {
                    Some(written) => self.nulls.admits("", written),
                    None => null_member || self.nulls.admits("", &member),
                };
                if admits {
                    nulls = nulls.saturating_add(1);
                }
                if !null_member {
                    kept.push(index);
                    members.push(member);
                }
            }
            let passes = match resolve(&written, path).and_then(Value::as_mapping) {
                Some(written) => self.nulls.admits_beside("", written, key),
                None => self.nulls.admits_beside("", mapping, key),
            };
            if self.too_deep(&union) {
                continue;
            }
            let admits_null = (key == "anyOf" || nulls == 1) && passes;
            if admits_null {
                mapping.insert(Value::from("nullable"), Value::Bool(true));
            } else if self.keeps_null_out(path, key, passes, &kept, mapping) {
                continue;
            } else {
                // `null` stays out, and every member keeps it out.
            }
            match kept.as_slice() {
                [] if replaced => {
                    mapping.remove(key);
                }
                [] => self.reject_null_only(&union),
                [written] if mapping.contains_key("allOf") => {
                    let at = pointer(&union, &written.to_string());
                    self.join_all_of(path, key, &at, mapping);
                }
                [written] => {
                    let at = pointer(&union, &written.to_string());
                    self.lone_member(path, key, &at, mapping);
                }
                _ => {
                    let moved = kept
                        .iter()
                        .enumerate()
                        .filter(|(now, written)| return now != *written)
                        .map(|(now, written)| {
                            return (pointer(&union, &now.to_string()), pointer(&union, &written.to_string()));
                        })
                        .collect();
                    self.moves.record(moved);
                }
            }
        }
    }

    /// Keep `null` out of every member of the union `key`, and of the schema
    /// at `path` that holds it, whose `type` may have let `null` in. `kept`
    /// gives where the document wrote each member.
    /// Report whether the union has no 3.0 form: a member admits only `null`,
    /// and so nothing once `null` is out, or a member admits `null` in a way
    /// the translation cannot take back while nothing beside the union keeps
    /// `null` out.
    fn keeps_null_out(&mut self, path: &str, key: &str, passes: bool, kept: &[usize], mapping: &mut Mapping) -> bool {
        let union = &pointer(path, key);
        let Some(Value::Sequence(members)) = mapping.get_mut(key) else {
            return false;
        };
        let mut emptied = None;
        for (member, written) in members.iter_mut().zip(kept) {
            let emptied_here = member.as_mapping_mut().is_some_and(exclude_null_from);
            if emptied_here && emptied.is_none() {
                emptied = Some(*written);
            }
        }
        if let Some(written) = emptied {
            self.reject(
                &pointer(union, &written.to_string()),
                format!("a member of a `{key}` that keeps `null` out admits only `null`, so it admits no value, which has no 3.0 form"),
                "Drop the member.",
            );
            return true;
        }
        let unexcluded = members.iter().any(|member| return self.nulls.admits("", member));
        if self.too_deep(union) {
            return true;
        }
        if passes && unexcluded {
            self.reject(
                union,
                format!(
                    "a `{key}` in which more than one member admits `null` admits every value of those members but `null`, which has no 3.0 form"
                ),
                "Drop the `null` member, or keep `null` out of the other members.",
            );
            return true;
        }
        if exclude_null_from(mapping) {
            self.reject(
                &pointer(path, "enum"),
                format!("an `enum` of only `null` beside a `{key}` that keeps `null` out admits no value, which has no 3.0 form"),
                "Drop the `null` member, or the `enum`.",
            );
            return true;
        }
        return false;
    }

    /// Add the one member left of a union, written at `written`, to the
    /// `allOf` beside the union. The value must match both, as it must match
    /// the union and the `allOf` in 3.1.
    fn join_all_of(&mut self, path: &str, key: &str, written: &str, mapping: &mut Mapping) {
        let Some(Value::Sequence(mut members)) = mapping.remove(key) else {
            return;
        };
        let Some(member) = members.pop() else {
            return;
        };
        let Some(Value::Sequence(all_of)) = mapping.get_mut("allOf") else {
            return;
        };
        let now = pointer(&pointer(path, "allOf"), &all_of.len().to_string());
        let marks = access_marks(&member);
        all_of.push(member);
        mapping.extend(marks);
        self.moves.record(vec![(now, written.to_owned())]);
    }

    /// Put the one member left of a nullable union, written at `written`, in
    /// the place of the union `key`.
    ///
    /// When everything else the schema says only documents the value, or
    /// checks it on its own as a `maxLength` does, the member's keywords join
    /// the schema, as `type: [T, "null"]` reads. Else
    /// the member is the one member of an `allOf`, or gives its own members
    /// when it is an `allOf` and nothing else, as 3.0 writes a nullable
    /// composition.
    fn lone_member(&mut self, path: &str, key: &str, written: &str, mapping: &mut Mapping) {
        let Some(Value::Sequence(mut members)) = mapping.remove(key) else {
            return;
        };
        let Some(member) = members.pop() else {
            return;
        };
        let joins = member.as_mapping().filter(|member| {
            return !member.contains_key("$ref")
                && mapping
                    .keys()
                    .all(|key| return key.as_str() == Some("nullable") || describes(key) || alone(key))
                && member.keys().all(|key| {
                    // The union decides `nullable`, so the member's never
                    // joins. A key both write must only document, so that the
                    // schema's may win: a `readOnly` or `writeOnly` the member
                    // writes still holds beside the schema's.
                    return key.as_str() == Some("nullable") || !mapping.contains_key(key) || documents(key);
                });
        });
        if let Some(member) = joins {
            let mut moved = Vec::new();
            for (name, value) in member {
                if name.as_str() == Some("nullable") || mapping.contains_key(name) {
                    continue;
                }
                if let Some(name) = name.as_str() {
                    moved.push((pointer(path, name), pointer(written, name)));
                }
                mapping.insert(name.clone(), value.clone());
            }
            self.moves.record(moved);
            return;
        }
        let all_of = pointer(path, "allOf");
        let lone = member
            .as_mapping()
            .filter(|member| return member.len() == 1)
            .and_then(|member| return member.get("allOf"))
            .filter(|inner| return inner.is_sequence())
            .cloned();
        if let Some(inner) = lone {
            mapping.insert(Value::from("allOf"), inner);
            self.moves.record(vec![(all_of, pointer(written, "allOf"))]);
            return;
        }
        mapping.extend(access_marks(&member));
        mapping.insert(Value::from("allOf"), Value::Sequence(vec![member]));
        self.moves.record(vec![(pointer(&all_of, "0"), written.to_owned())]);
    }

    /// Rewrite `const` as the one-value `enum` that means the same.
    ///
    /// A `const` admits one value, so it admits only that value's type. A
    /// schema that writes no `type` takes it from the value, which 3.1
    /// documents leave out and the generator needs to emit an enum.
    fn constant(&mut self, path: &str, mapping: &mut Mapping, replaced: bool) {
        let Some(value) = mapping.remove("const") else {
            return;
        };
        if value.is_null() {
            if !replaced {
                self.reject_null_only(&pointer(path, "const"));
            }
            return;
        }
        if mapping.contains_key("enum") {
            self.reject(
                &pointer(path, "const"),
                "a schema that declares both `const` and `enum` admits the values both admit, which the generator does not compute",
                "Keep one of the two. `const: <v>` means `enum: [<v>]`.",
            );
            return;
        }
        if !mapping.contains_key("type")
            && let Some(name) = scalar_type(&value)
        {
            mapping.insert(Value::from("type"), Value::from(name));
        }
        mapping.insert(Value::from("enum"), Value::Sequence(vec![value]));
        self.moves.record(vec![(pointer(path, "enum"), pointer(path, "const"))]);
    }

    /// Move a `$ref` that sits beside other keywords into the first member of
    /// an `allOf`.
    ///
    /// In 3.1 a `$ref` applies beside the keywords around it, and in 3.0 it
    /// replaces them. The `allOf` is how 3.0 writes the 3.1 meaning. A keyword
    /// that only documents, or an `x-go-` key the generator ignores, needs no
    /// wrapper, and is dropped from a `$ref` that has nothing else beside it.
    /// Report whether it did.
    fn wrap_reference(&mut self, path: &str, mapping: &mut Mapping) -> bool {
        let Some(reference) = mapping.get("$ref").cloned() else {
            return false;
        };
        if mapping
            .keys()
            .all(|key| return key.as_str() == Some("$ref") || documents_only(key))
        {
            mapping.retain(|key, _| return key.as_str() == Some("$ref"));
            return false;
        }
        // An `allOf` that is not a list stays as written, for the inspection
        // to reject.
        if mapping.get("allOf").is_some_and(|all_of| return !all_of.is_sequence()) {
            return false;
        }
        mapping.remove("$ref");
        let mut member = Mapping::new();
        member.insert(Value::from("$ref"), reference);
        let member = Value::Mapping(member);
        let all_of = pointer(path, "allOf");
        let mut moved = vec![(pointer(&all_of, "0"), path.to_owned())];
        match mapping.get_mut("allOf") {
            Some(Value::Sequence(members)) => {
                for written in 0..members.len() {
                    let now = written.saturating_add(1);
                    moved.push((
                        pointer(&all_of, &now.to_string()),
                        pointer(&all_of, &written.to_string()),
                    ));
                }
                members.insert(0, member);
            }
            Some(_) | None => {
                mapping.insert(Value::from("allOf"), Value::Sequence(vec![member]));
            }
        }
        self.moves.record(moved);
        return true;
    }

    /// Move the keywords that shape an object, written beside a `$ref`, into
    /// a member of their own at the end of the `allOf` that holds the `$ref`.
    /// The value must match both, and the generator merges the members of an
    /// `allOf` of objects into one type. The member says `type: object`, as
    /// the generator reads only an object there; the `$ref` it extends names
    /// an object, or the generator rejects the `allOf`.
    ///
    /// It runs once the schema is in its 3.0 form, since the walk does not
    /// visit the member it makes.
    fn extend_reference(&mut self, path: &str, mapping: &mut Mapping) {
        let object = mapping
            .get("type")
            .is_none_or(|declared| return declared.as_str() == Some("object"));
        let shaped = OBJECT_SHAPE.iter().any(|key| return mapping.contains_key(*key));
        if !object || !shaped {
            return;
        }
        let Some(Value::Sequence(members)) = mapping.get("allOf") else {
            return;
        };
        let at = pointer(&pointer(path, "allOf"), &members.len().to_string());
        let mut member = Mapping::new();
        member.insert(Value::from("type"), Value::from("object"));
        let mut moved = Vec::new();
        for key in OBJECT_SHAPE {
            if let Some(value) = mapping.remove(key) {
                moved.push((pointer(&at, key), pointer(path, key)));
                member.insert(Value::from(key), value);
            }
        }
        if let Some(Value::Sequence(members)) = mapping.get_mut("allOf") {
            members.push(Value::Mapping(member));
        }
        self.moves.record(moved);
    }
}

/// What `null` validates against, as the documents write their schemas.
///
/// A schema admits `null` when each keyword it writes does: a `type` that
/// names `null`, or `nullable: true`; a `const` or an `enum` that holds
/// `null`; the schema a `$ref` names; each member of an `allOf`, a member of
/// an `anyOf`, and exactly one member of a `oneOf`; and a `not` whose schema
/// keeps `null` out. Every other keyword constrains only strings, numbers,
/// objects, or arrays, so `null` passes it. The 3.1 form and the 3.0 form
/// read alike, since a union reads its members once they are translated, and
/// a `$ref` reads the schema it names as the document writes it.
struct Nulls<'a> {
    /// The document the translation reads, as it is written.
    written: Rc<Value>,
    /// The other documents a `$ref` names.
    documents: &'a dyn Documents,
    /// What the schema each `$ref` resolved so far names admits, by its
    /// document and pointer.
    known: HashMap<String, bool>,
    /// The `$ref`s being resolved, so a schema that names itself ends.
    resolving: HashSet<String>,
    /// Whether the resolution in progress met a `$ref` it did not follow, a
    /// cycle or a chain too long. What it found then depends on the path that
    /// reached it, so it is not kept in `known`.
    cut: bool,
    /// Whether a chain of `$ref`s longer than the loader follows cut a
    /// resolution short since the translation last asked. What `null` does
    /// then is not known, and the translation rejects the schema that asked.
    deep: bool,
    /// Whether each document a `$ref` named is an OpenAPI 3.0 document, in
    /// which a `$ref` replaces the keys beside it.
    legacy: HashMap<String, bool>,
}

impl Nulls<'_> {
    /// Whether `null` validates against `schema`, written in `file`, or in
    /// the document the translation reads when `file` is empty.
    fn admits(&mut self, file: &str, schema: &Value) -> bool {
        return match schema {
            Value::Bool(admits) => *admits,
            Value::Mapping(mapping) => self.admits_beside(file, mapping, ""),
            _ => false,
        };
    }

    /// Whether `null` validates against each keyword of `mapping` but `skip`.
    fn admits_beside(&mut self, file: &str, mapping: &Mapping, skip: &str) -> bool {
        if let Some(target) = mapping.get("$ref").and_then(Value::as_str)
            && self.is_legacy(file)
        {
            return self.reference(file, target);
        }
        if mapping.get("nullable") == Some(&Value::Bool(true)) {
            return true;
        }
        for (key, value) in mapping {
            let Some(key) = key.as_str().filter(|key| return *key != skip) else {
                continue;
            };
            let admits = match key {
                "type" => names_null(value),
                "const" => value.is_null(),
                "enum" => value
                    .as_sequence()
                    .is_some_and(|values| return values.iter().any(Value::is_null)),
                "$ref" => value.as_str().is_some_and(|target| return self.reference(file, target)),
                "allOf" => sequence(value).iter().all(|member| return self.admits(file, member)),
                "anyOf" => sequence(value).iter().any(|member| return self.admits(file, member)),
                "oneOf" => {
                    sequence(value)
                        .iter()
                        .filter(|member| return self.admits(file, member))
                        .count()
                        == 1
                }
                "not" => !self.admits(file, value),
                _ => true,
            };
            if !admits {
                return false;
            }
        }
        return true;
    }

    /// Whether `file`, a document a `$ref` named, is an OpenAPI 3.0 document.
    /// The document the translation reads is 3.1.
    fn is_legacy(&mut self, file: &str) -> bool {
        if file.is_empty() {
            return false;
        }
        if let Some(legacy) = self.legacy.get(file) {
            return *legacy;
        }
        let legacy = self
            .documents
            .written(file)
            .is_some_and(|document| return matches!(Dialect::of(file, &document), Ok(Dialect::V3_0)));
        self.legacy.insert(file.to_owned(), legacy);
        return legacy;
    }

    /// Whether `null` validates against the schema `target` names, a `$ref`
    /// written in `file`. A schema that cannot be found, or that names itself
    /// before it says anything else, reads as one that keeps `null` out; the
    /// loader reports a `$ref` it cannot resolve. A chain of `$ref`s longer
    /// than the loader follows ends there and sets `deep`.
    fn reference(&mut self, file: &str, target: &str) -> bool {
        let (named, fragment) = target.split_once('#').unwrap_or((target, ""));
        let file = if named.is_empty() { file } else { named };
        let key = format!("{file}#{fragment}");
        if let Some(admits) = self.known.get(&key) {
            return *admits;
        }
        if self.resolving.len() >= crate::loader::MAX_REF_DEPTH {
            self.deep = true;
            self.cut = true;
            return false;
        }
        if !self.resolving.insert(key.clone()) {
            self.cut = true;
            return false;
        }
        let outer = std::mem::take(&mut self.cut);
        let document = if file.is_empty() {
            Some(Rc::clone(&self.written))
        } else {
            self.documents.written(file)
        };
        let admits = document
            .as_deref()
            .and_then(|document| return resolve(document, fragment))
            .is_some_and(|schema| return self.admits(file, schema));
        self.resolving.remove(&key);
        if !self.cut {
            self.known.insert(key, admits);
        }
        self.cut = self.cut || outer;
        return admits;
    }
}

/// The `readOnly: true` and `writeOnly: true` a member of a union writes.
/// The member that takes the union's place in an `allOf` gives them to the
/// schema that holds the `allOf` as well, since a field reads its access
/// from its own schema and not from an inline member; the schema's own
/// `false` gives way, as the mark holds wherever the value is read.
fn access_marks(member: &Value) -> Vec<(Value, Value)> {
    return ["readOnly", "writeOnly"]
        .into_iter()
        .filter(|mark| return member.get(*mark) == Some(&Value::Bool(true)))
        .map(|mark| return (Value::from(mark), Value::Bool(true)))
        .collect();
}

/// Whether a `type`, as 3.0 or 3.1 writes it, names `null`.
fn names_null(declared: &Value) -> bool {
    return match declared {
        Value::String(name) => name == NULL,
        Value::Sequence(names) => names.iter().any(|name| return name.as_str() == Some(NULL)),
        _ => false,
    };
}

/// The members of a list keyword, or none when it writes no list.
fn sequence(value: &Value) -> &[Value] {
    return value.as_sequence().map_or(&[], Vec::as_slice);
}

/// The node at the JSON pointer `fragment` in `document`.
fn resolve<'v>(document: &'v Value, fragment: &str) -> Option<&'v Value> {
    if fragment.is_empty() {
        return Some(document);
    }
    return fragment
        .strip_prefix('/')?
        .split('/')
        .try_fold(document, |node, token| {
            let token = token.replace("~1", "/").replace("~0", "~");
            return match node {
                Value::Mapping(mapping) => mapping.get(token.as_str()),
                Value::Sequence(values) => token.parse::<usize>().ok().and_then(|index| return values.get(index)),
                _ => None,
            };
        });
}

/// Keep `null` out of a translated member of a union: drop its `nullable`,
/// and `null` from its `enum`, with the name each extension gives it. Report
/// whether that leaves the `enum` empty.
fn exclude_null_from(mapping: &mut Mapping) -> bool {
    mapping.remove("nullable");
    let Some(Value::Sequence(values)) = mapping.get_mut("enum") else {
        return false;
    };
    let keep: Vec<bool> = values.iter().map(|value| return !value.is_null()).collect();
    if keep.iter().all(|kept| return *kept) {
        return false;
    }
    let mut kept = keep.iter();
    values.retain(|_| return kept.next().copied().unwrap_or(true));
    let emptied = values.is_empty();
    for extension in ENUM_NAMES {
        if let Some(Value::Sequence(names)) = mapping.get_mut(extension)
            && names.len() == keep.len()
        {
            let mut kept = keep.iter();
            names.retain(|_| return kept.next().copied().unwrap_or(true));
        }
    }
    return emptied;
}

/// Whether a release of the OpenAPI base dialect is a date, `YYYY-MM-DD`.
fn is_date(release: &str) -> bool {
    let digits = |part: &str, length: usize| {
        return part.len() == length && part.bytes().all(|byte| return byte.is_ascii_digit());
    };
    let parts: Vec<&str> = release.split('-').collect();
    return matches!(parts.as_slice(), [year, month, day] if digits(year, 4) && digits(month, 2) && digits(day, 2));
}

/// Whether the schema's `enum`, if it writes one, holds `null`.
fn enum_admits_null(mapping: &Mapping) -> bool {
    return mapping
        .get("enum")
        .and_then(Value::as_sequence)
        .is_none_or(|values| return values.iter().any(Value::is_null));
}

/// Whether a key describes the value without constraining it: a key that
/// only documents, an `x-` extension, or one of [`DESCRIPTIONS`]. Such a key
/// means the same in the schema that holds the member of a union as in the
/// member, so the member's keywords can join it, and where both write one,
/// the schema's wins.
fn describes(key: &Value) -> bool {
    return key
        .as_str()
        .is_some_and(|key| return key.starts_with("x-") || DESCRIPTIONS.contains(&key))
        || documents_only(key);
}

/// Whether a key is one of [`ALONE`], which checks the value on its own.
fn alone(key: &Value) -> bool {
    return key.as_str().is_some_and(|key| return ALONE.contains(&key));
}

/// Whether a key only documents the value, so that one schema's may stand
/// for another's.
fn documents(key: &Value) -> bool {
    return key.as_str().is_some_and(|key| return DOCUMENTATION.contains(&key)) || documents_only(key);
}

/// Drop the `nullable` that the translation set when an `enum` beside it
/// keeps `null` out, as `type: [T, "null"]` beside `const: v` does.
fn exclude_null(mapping: &mut Mapping) {
    if !enum_admits_null(mapping) {
        mapping.remove("nullable");
    }
}

/// Whether a key only documents the value: a catalogue annotation, or an
/// `x-go-` key, which the generator ignores.
fn documents_only(key: &Value) -> bool {
    let Some(key) = key.as_str() else {
        return false;
    };
    if key.starts_with(GO_EXTENSION) {
        return true;
    }
    return catalogue::field(Context::Schema, Dialect::V3_1, key)
        .is_some_and(|field| return matches!(field.handling, Handling::Annotation));
}

/// The schema type of a scalar value, or `None` for `null`, a list, or a map.
fn scalar_type(value: &Value) -> Option<&'static str> {
    return match value {
        Value::String(_) => Some("string"),
        Value::Bool(_) => Some("boolean"),
        Value::Number(number) if number.is_f64() => Some("number"),
        Value::Number(_) => Some("integer"),
        Value::Null | Value::Sequence(_) | Value::Mapping(_) | Value::Tagged(_) => None,
    };
}

/// Whether `member` admits only `null` and says nothing else that the
/// generator reads.
fn is_null_member(member: &Value) -> bool {
    let Some(mapping) = member.as_mapping() else {
        return false;
    };
    let only_null = |value: &Value| {
        return match value {
            Value::String(name) => name == NULL,
            Value::Sequence(names) => !names.is_empty() && names.iter().all(|name| return name.as_str() == Some(NULL)),
            _ => false,
        };
    };
    let mut admits_null = false;
    for (key, value) in mapping {
        let Some(key) = key.as_str() else {
            return false;
        };
        match key {
            "type" if only_null(value) => admits_null = true,
            "const" if value.is_null() => admits_null = true,
            "enum"
                if value
                    .as_sequence()
                    .is_some_and(|values| return !values.is_empty() && values.iter().all(Value::is_null)) =>
            {
                admits_null = true;
            }
            _ if NULL_MEMBER_ANNOTATIONS.contains(&key) => {}
            _ => return false,
        }
    }
    return admits_null;
}

/// Rewrite a numeric `exclusiveMinimum` or `exclusiveMaximum` as the 3.0 pair
/// of a bound and a flag.
///
/// JSON Schema applies both bounds when a schema writes both, and only the
/// tighter one decides. 3.0 has one bound per side, so the tighter one stays.
/// An inclusive bound at the same value is the looser of the two. An integer
/// past a bound that is not an integer is at least the next integer, which is
/// an inclusive bound the generator reads as an integer.
///
/// Report the bounds of an integer written with a fraction at or past 2^53.
/// Parsing rounded such a bound to a float that holds no fraction, so which
/// integer comes next is not known.
fn exclusive_bounds(mapping: &mut Mapping) -> Vec<&'static str> {
    let mut inexact = Vec::new();
    let integer = mapping.get("type").and_then(Value::as_str) == Some("integer");
    for (exclusive, inclusive, tighter) in [
        ("exclusiveMinimum", "minimum", Ordering::Greater),
        ("exclusiveMaximum", "maximum", Ordering::Less),
    ] {
        let Some(Value::Number(bound)) = mapping.get(exclusive).cloned() else {
            continue;
        };
        if integer && !bound.is_i64() && !bound.is_u64() {
            let Some(bound) = bound.as_f64().filter(|bound| return bound.abs() < EXACT_FLOAT) else {
                inexact.push(exclusive);
                continue;
            };
            // Below 2^53 a float holds every integer, so its floor and its
            // ceiling are exact, and so is the step from them.
            let edge = if tighter == Ordering::Greater {
                bound.floor()
            } else {
                bound.ceil()
            };
            let next = format!("{edge:.0}").parse::<i64>().ok().and_then(|edge| {
                return if tighter == Ordering::Greater {
                    edge.checked_add(1)
                } else {
                    edge.checked_sub(1)
                };
            });
            if let Some(next) = next.map(serde_yaml::Number::from) {
                let inclusive_holds = mapping.get(inclusive).is_some_and(|other| {
                    return matches!(other, Value::Number(other)
                        if compare(other, &next).is_some_and(|order| return order != tighter.reverse()));
                });
                mapping.remove(exclusive);
                if !inclusive_holds {
                    mapping.insert(Value::from(inclusive), Value::Number(next));
                }
                continue;
            }
        }
        let inclusive_is_tighter = mapping.get(inclusive).is_some_and(
            |other| return matches!(other, Value::Number(other) if compare(other, &bound) == Some(tighter)),
        );
        if inclusive_is_tighter {
            mapping.remove(exclusive);
        } else {
            mapping.insert(Value::from(inclusive), Value::Number(bound));
            mapping.insert(Value::from(exclusive), Value::Bool(true));
        }
    }
    return inexact;
}

/// Compare two YAML numbers, exactly when both are integers.
fn compare(left: &serde_yaml::Number, right: &serde_yaml::Number) -> Option<Ordering> {
    if let (Some(left), Some(right)) = (left.as_i64(), right.as_i64()) {
        return Some(left.cmp(&right));
    }
    if let (Some(left), Some(right)) = (left.as_u64(), right.as_u64()) {
        return Some(left.cmp(&right));
    }
    return left.as_f64()?.partial_cmp(&right.as_f64()?);
}

/// Rewrite the content keywords as the 3.0 formats that mean the same.
///
/// The 3.1 specification gives the pairs: raw binary is a schema with a
/// `contentMediaType` and no `type`, where 3.0 writes `format: binary`, and
/// base64 text is a string with `contentEncoding: base64`, where 3.0 writes
/// `format: byte`. A string with a `contentMediaType` and no encoding is text
/// of that media type, and stays a string. A `format` the document writes
/// wins, and the content keywords beside it only document.
///
/// A JSON media type says the value is JSON, which a schema with no `type`
/// admits in any form, so such a schema stays untyped. A `text/` media type
/// is text, which is a string. A `contentSchema` describes the content once
/// decoded, and changes neither.
fn content(mapping: &mut Mapping) {
    let format = mapping.get("format").and_then(Value::as_str);
    let encoding = mapping.get("contentEncoding").and_then(Value::as_str);
    if encoding == Some("base64") && format.is_none_or(|format| return format == "byte") {
        mapping.remove("contentEncoding");
        mapping.insert(Value::from("format"), Value::from("byte"));
        return;
    }
    let media = mapping.get("contentMediaType").and_then(Value::as_str);
    let raw = media.is_some_and(|media| return !is_json(media))
        && !mapping.contains_key("contentEncoding")
        && !mapping.contains_key("type")
        && format.is_none_or(|format| return format == "binary");
    let text = media.is_some_and(is_text);
    if raw {
        mapping.insert(Value::from("type"), Value::from("string"));
        if !text {
            mapping.insert(Value::from("format"), Value::from("binary"));
        }
    }
}

/// Whether a media type is JSON: `application/json`, or a type with the
/// `+json` suffix, whatever its parameters.
fn is_json(media: &str) -> bool {
    let essence = essence(media);
    return essence == "application/json" || essence.ends_with("+json");
}

/// Whether a media type is text: a type of the `text/` top-level type.
fn is_text(media: &str) -> bool {
    return essence(media).starts_with("text/");
}

/// A media type without its parameters, in lower case.
fn essence(media: &str) -> String {
    return media.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The documents beside the one translated, by the name a `$ref` gives.
    struct Beside(Vec<(&'static str, &'static str)>);

    impl Documents for Beside {
        fn written(&self, file: &str) -> Option<Rc<Value>> {
            return self
                .0
                .iter()
                .find(|(name, _)| return *name == file)
                .map(|(_, text)| return Rc::new(serde_yaml::from_str(text).expect("parse YAML")));
        }
    }

    fn translated(yaml: &str) -> Result<Value> {
        return translated_beside(yaml, &Beside(Vec::new()));
    }

    fn translated_beside(yaml: &str, documents: &Beside) -> Result<Value> {
        let mut value: Value = serde_yaml::from_str(yaml).expect("parse YAML");
        translate("spec.yaml", &mut value, documents)?;
        return Ok(value);
    }

    /// A schema at `components.schemas.S`, translated.
    fn schema(yaml: &str) -> Result<Value> {
        let document = format!("openapi: 3.1.0\ncomponents:\n  schemas:\n    S: {yaml}\n");
        let value = translated(&document)?;
        return Ok(value["components"]["schemas"]["S"].clone());
    }

    fn yaml(text: &str) -> Value {
        return serde_yaml::from_str(text).expect("parse YAML");
    }

    #[test]
    fn schema_constructs_become_their_3_0_form() {
        for (written, expected) in [
            ("{type: [string, 'null']}", "{type: string, nullable: true}"),
            ("{type: ['null', integer, integer]}", "{type: integer, nullable: true}"),
            ("{type: [string]}", "{type: string}"),
            ("{type: string}", "{type: string}"),
            ("{const: on}", "{type: string, enum: [on]}"),
            ("{const: 3}", "{type: integer, enum: [3]}"),
            ("{const: 0.5}", "{type: number, enum: [0.5]}"),
            ("{const: true}", "{type: boolean, enum: [true]}"),
            ("{type: string, const: x}", "{type: string, enum: [x]}"),
            ("{const: [1]}", "{enum: [[1]]}"),
            (
                "{type: integer, exclusiveMinimum: 0}",
                "{type: integer, exclusiveMinimum: true, minimum: 0}",
            ),
            (
                "{type: number, minimum: 5, exclusiveMinimum: 1, exclusiveMaximum: 9.5}",
                "{type: number, minimum: 5, exclusiveMaximum: true, maximum: 9.5}",
            ),
            (
                "{type: integer, minimum: 3, exclusiveMinimum: 3}",
                "{type: integer, minimum: 3, exclusiveMinimum: true}",
            ),
            (
                "{type: integer, maximum: 3, exclusiveMaximum: 4}",
                "{type: integer, maximum: 3}",
            ),
            ("{type: integer, exclusiveMaximum: false}", "{type: integer}"),
            ("{type: string, nullable: false}", "{type: string}"),
            (
                "{type: string, contentEncoding: base64}",
                "{type: string, format: byte}",
            ),
            (
                "{contentMediaType: image/png}",
                "{contentMediaType: image/png, type: string, format: binary}",
            ),
            (
                "{type: string, contentMediaType: application/jwt}",
                "{type: string, contentMediaType: application/jwt}",
            ),
            (
                "{type: string, contentEncoding: base64url}",
                "{type: string, contentEncoding: base64url}",
            ),
            ("{$ref: '#/components/schemas/T'}", "{$ref: '#/components/schemas/T'}"),
            (
                "{$ref: '#/components/schemas/T', title: t, x-go-name: G}",
                "{$ref: '#/components/schemas/T'}",
            ),
            (
                "{$ref: '#/components/schemas/T', description: d}",
                "{description: d, allOf: [{$ref: '#/components/schemas/T'}]}",
            ),
            (
                "{$ref: '#/components/schemas/T', allOf: [{type: object}]}",
                "{allOf: [{$ref: '#/components/schemas/T'}, {type: object}]}",
            ),
            (
                "{anyOf: [{$ref: '#/components/schemas/T'}, {type: 'null'}]}",
                "{nullable: true, allOf: [{$ref: '#/components/schemas/T'}]}",
            ),
            (
                "{oneOf: [{type: 'null', description: none}, {type: string}, {type: integer}]}",
                "{oneOf: [{type: string}, {type: integer}], nullable: true}",
            ),
            (
                "{x-rust-type: i64, anyOf: [{allOf: [{$ref: '#/components/schemas/T'}, {minLength: 5}]}, {type: 'null'}]}",
                "{x-rust-type: i64, nullable: true, allOf: [{$ref: '#/components/schemas/T'}, {minLength: 5}]}",
            ),
            (
                "{description: d, oneOf: [{const: null}, {$ref: '#/components/schemas/T'}]}",
                "{description: d, nullable: true, allOf: [{$ref: '#/components/schemas/T'}]}",
            ),
            (
                "{type: object, additionalProperties: false}",
                "{type: object, additionalProperties: false}",
            ),
            (
                "{type: object, properties: {a: true}}",
                "{type: object, properties: {a: {}}}",
            ),
            (
                "{type: array, items: {type: [string, 'null']}}",
                "{type: array, items: {type: string, nullable: true}}",
            ),
            ("{x-rust-type: Value, type: [string, integer]}", "{x-rust-type: Value}"),
            (
                "{x-rust-type: Value, properties: {a: false}}",
                "{x-rust-type: Value, properties: {a: {}}}",
            ),
            (
                "{$schema: 'https://spec.openapis.org/oas/3.1/dialect/base', type: string}",
                "{type: string}",
            ),
            (
                "{$schema: 'https://json-schema.org/draft/2020-12/schema#', type: string}",
                "{type: string}",
            ),
            // The one member left of a nullable union takes its place when
            // nothing beside the union says more than documentation, or than
            // a keyword that checks the value on its own.
            (
                "{anyOf: [{type: string}, {type: 'null'}]}",
                "{type: string, nullable: true}",
            ),
            (
                "{anyOf: [{type: string}, {type: 'null'}], maxLength: 5}",
                "{maxLength: 5, nullable: true, type: string}",
            ),
            (
                "{oneOf: [{type: integer}, {type: 'null'}], exclusiveMinimum: 1.5}",
                "{nullable: true, type: integer, minimum: 2}",
            ),
            (
                "{anyOf: [{type: string, maxLength: 3}, {type: 'null'}], maxLength: 5}",
                "{maxLength: 5, nullable: true, allOf: [{type: string, maxLength: 3}]}",
            ),
            (
                "{anyOf: [{type: object, additionalProperties: false}, {type: 'null'}], properties: {a: {type: string}}}",
                "{properties: {a: {type: string}}, nullable: true, allOf: [{type: object, additionalProperties: false}]}",
            ),
            (
                "{description: d, anyOf: [{type: integer, minimum: 1, description: n}, {type: 'null'}]}",
                "{description: d, nullable: true, type: integer, minimum: 1}",
            ),
            // A keyword beside the union that keeps `null` out wins.
            (
                "{type: object, oneOf: [{$ref: '#/components/schemas/T'}, {type: 'null'}]}",
                "{type: object, allOf: [{$ref: '#/components/schemas/T'}]}",
            ),
            ("{type: [string, 'null'], const: x}", "{type: string, enum: [x]}"),
            (
                "{type: [string, 'null'], enum: [a, null]}",
                "{type: string, nullable: true, enum: [a, null]}",
            ),
            // A `oneOf` admits `null` only when one member alone admits it.
            (
                "{oneOf: [{type: 'null'}, {const: null}, {type: string}]}",
                "{type: string}",
            ),
            (
                "{oneOf: [{type: [integer, 'null']}, {type: 'null'}]}",
                "{type: integer}",
            ),
            (
                "{anyOf: [{type: [integer, 'null']}, {type: 'null'}]}",
                "{type: integer, nullable: true}",
            ),
            // An empty `enum` admits nothing, and is not a `null` member.
            (
                "{anyOf: [{type: string}, {enum: []}]}",
                "{anyOf: [{type: string}, {enum: []}]}",
            ),
            ("{type: string, not: false}", "{type: string}"),
            ("{type: integer, exclusiveMinimum: 0.5}", "{type: integer, minimum: 1}"),
            ("{type: integer, exclusiveMaximum: 2.0}", "{type: integer, maximum: 1}"),
            (
                "{type: integer, maximum: 5, exclusiveMaximum: 9.5}",
                "{type: integer, maximum: 5}",
            ),
            (
                "{type: integer, minimum: 0, exclusiveMinimum: 0.5}",
                "{type: integer, minimum: 1}",
            ),
            // JSON content is a JSON value, which a schema with no `type`
            // admits in any form.
            (
                "{contentMediaType: application/json}",
                "{contentMediaType: application/json}",
            ),
            (
                "{contentMediaType: 'application/problem+json; charset=utf-8'}",
                "{contentMediaType: 'application/problem+json; charset=utf-8'}",
            ),
            // Text is a string, and a `contentSchema` describes the decoded
            // content, not the value.
            (
                "{contentMediaType: text/csv}",
                "{contentMediaType: text/csv, type: string}",
            ),
            (
                "{contentMediaType: application/cbor, contentSchema: {type: object}}",
                "{contentMediaType: application/cbor, contentSchema: {type: object}, type: string, format: binary}",
            ),
            // The one member left joins an `allOf` beside the union, and a
            // member of the `allOf` that keeps `null` out keeps it out.
            (
                "{allOf: [{type: object}], anyOf: [{type: string}, {type: 'null'}]}",
                "{allOf: [{type: object}, {type: string}]}",
            ),
            (
                "{$ref: '#/components/schemas/T', oneOf: [{required: [a]}, {type: 'null'}]}",
                "{allOf: [{$ref: '#/components/schemas/T'}, {required: [a]}]}",
            ),
            (
                "{allOf: [{type: string}], anyOf: [{type: integer}, {type: boolean}, {type: 'null'}]}",
                "{allOf: [{type: string}], anyOf: [{type: integer}, {type: boolean}]}",
            ),
            (
                "{allOf: [{type: [string, 'null']}], anyOf: [{minLength: 1}, {type: 'null'}]}",
                "{allOf: [{type: string, nullable: true}, {minLength: 1}], nullable: true}",
            ),
            // A member's own `enum` joins the nullable schema as it was.
            (
                "{anyOf: [{const: ok}, {type: 'null'}]}",
                "{type: string, enum: [ok], nullable: true}",
            ),
            (
                "{anyOf: [{type: string, enum: [red, blue]}, {type: 'null'}]}",
                "{type: string, enum: [red, blue], nullable: true}",
            ),
            (
                "{anyOf: [{type: [string, 'null'], enum: [s, m]}, {type: 'null'}]}",
                "{type: string, enum: [s, m], nullable: true}",
            ),
            // A `oneOf` member whose `enum` holds `null` matches it a second
            // time, so the union keeps `null` out of it.
            // A `type` keeps `null` out of a member whose `enum` holds it.
            (
                "{oneOf: [{type: string, enum: [a, null]}, {type: 'null'}]}",
                "{type: string, enum: [a, null], nullable: true}",
            ),
            // A union that keeps `null` out keeps it out of its members too.
            (
                "{oneOf: [{type: [integer, 'null']}, {type: string}, {type: 'null'}]}",
                "{oneOf: [{type: integer}, {type: string}]}",
            ),
            // A union that keeps `null` out drops it from each member's
            // `enum`, and the name each extension gives it.
            (
                "{oneOf: [{type: [string, 'null'], enum: [null, a, b], x-enum-varnames: [Null, A, B]}, {type: 'null'}]}",
                "{type: string, enum: [a, b], x-enum-varnames: [A, B]}",
            ),
            // A key both write that does more than document keeps the member
            // apart, in an `allOf`, and the member gives its access marks to
            // the schema.
            (
                "{writeOnly: false, anyOf: [{type: string, writeOnly: true}, {type: 'null'}]}",
                "{writeOnly: true, nullable: true, allOf: [{type: string, writeOnly: true}]}",
            ),
            (
                "{maxLength: 5, allOf: [{minLength: 1}], oneOf: [{type: string, readOnly: true}, {type: 'null'}]}",
                "{maxLength: 5, readOnly: true, nullable: true, allOf: [{minLength: 1}, {type: string, readOnly: true}]}",
            ),
            // A type list admits `null` only where the rest of the schema does.
            (
                "{type: [string, 'null'], allOf: [{type: string}]}",
                "{type: string, allOf: [{type: string}]}",
            ),
            // A custom type that reads several types stays nullable.
            (
                "{x-rust-type: 'crate::Scalar', type: [string, integer, 'null']}",
                "{x-rust-type: 'crate::Scalar', nullable: true}",
            ),
            // Keywords that shape an object beside a `$ref` extend it.
            (
                "{$ref: '#/components/schemas/T', description: d, type: object, properties: {id: {type: string}}, required: [id]}",
                "{description: d, allOf: [{$ref: '#/components/schemas/T'}, {type: object, properties: {id: {type: string}}, required: [id]}]}",
            ),
            (
                "{$ref: '#/components/schemas/T', maxLength: 5}",
                "{allOf: [{$ref: '#/components/schemas/T'}], maxLength: 5}",
            ),
            // A keyword the generator does not read generates no type, so a
            // construct below it with no Rust type is no error.
            (
                "{type: array, items: {type: [string, 'null']}, contains: {type: 'null'}}",
                "{type: array, items: {type: string, nullable: true}, contains: {}}",
            ),
            (
                "{contentMediaType: application/json, contentSchema: false}",
                "{contentMediaType: application/json, contentSchema: {}}",
            ),
            ("{oneOf: [{enum: [a, null]}, {type: 'null'}]}", "{enum: [a]}"),
            (
                "{type: integer, exclusiveMinimum: 9007199254740991.0}",
                "{type: integer, minimum: 9007199254740992}",
            ),
            (
                "{type: integer, exclusiveMaximum: -9007199254740991.0}",
                "{type: integer, maximum: -9007199254740992}",
            ),
            (
                "{type: integer, exclusiveMinimum: 4503599627370495.5}",
                "{type: integer, minimum: 4503599627370496}",
            ),
            (
                "{type: integer, exclusiveMaximum: -0.5}",
                "{type: integer, maximum: -1}",
            ),
            (
                "{type: integer, exclusiveMinimum: 9007199254740993}",
                "{type: integer, exclusiveMinimum: true, minimum: 9007199254740993}",
            ),
        ] {
            assert_eq!(schema(written).expect(written), yaml(expected), "{written}");
        }
    }

    /// Each rejected construct names its own location and keyword.
    #[test]
    fn constructs_without_a_3_0_form_are_rejected_where_they_are_written() {
        for (written, at) in [
            ("{type: [string, integer]}", "/components/schemas/S/type"),
            ("{type: ['null']}", "/components/schemas/S/type"),
            ("{type: 'null'}", "/components/schemas/S/type"),
            ("{type: [1]}", "/components/schemas/S/type"),
            ("{type: string, nullable: true}", "/components/schemas/S/nullable"),
            (
                "{type: integer, minimum: 0, exclusiveMinimum: true}",
                "/components/schemas/S/exclusiveMinimum",
            ),
            // Parsing rounds these to a float that holds no fraction.
            (
                "{type: integer, exclusiveMinimum: 9007199254740993.0}",
                "/components/schemas/S/exclusiveMinimum",
            ),
            (
                "{type: integer, exclusiveMaximum: 9007199254740992.0}",
                "/components/schemas/S/exclusiveMaximum",
            ),
            (
                "{type: integer, exclusiveMinimum: 1.0e19}",
                "/components/schemas/S/exclusiveMinimum",
            ),
            ("{const: a, enum: [a, b]}", "/components/schemas/S/const"),
            ("{oneOf: [{type: 'null'}]}", "/components/schemas/S/oneOf"),
            (
                "{type: object, properties: {a: false}}",
                "/components/schemas/S/properties/a",
            ),
            (
                "{$schema: 'http://json-schema.org/draft-07/schema#'}",
                "/components/schemas/S/$schema",
            ),
            (
                "{properties: {a: {type: [string, integer]}}}",
                "/components/schemas/S/properties/a/type",
            ),
            ("{const: null}", "/components/schemas/S/const"),
            // `null` matches both members, so the union admits every value but
            // `null`, which 3.0 cannot write.
            ("{oneOf: [true, {type: 'null'}]}", "/components/schemas/S/oneOf"),
            ("{oneOf: [{}, {type: 'null'}]}", "/components/schemas/S/oneOf"),
            (
                "{oneOf: [{minLength: 1}, {type: 'null'}]}",
                "/components/schemas/S/oneOf",
            ),
            // A member admits `null` through a composition.
            (
                "{oneOf: [{allOf: [{type: [string, 'null']}]}, {type: 'null'}]}",
                "/components/schemas/S/oneOf",
            ),
            // A member that admits only `null` admits nothing once the union
            // keeps `null` out.
            (
                "{oneOf: [{type: [string, 'null'], enum: [null]}, {type: integer}, {type: 'null'}]}",
                "/components/schemas/S/oneOf/0",
            ),
            // A node is reported where the document writes it, before the
            // union or the `$ref` around it is reshaped.
            (
                "{oneOf: [{type: 'null'}, {type: [string, integer]}]}",
                "/components/schemas/S/oneOf/1/type",
            ),
            (
                "{$ref: '#/components/schemas/T', allOf: [{type: [string, integer]}]}",
                "/components/schemas/S/allOf/0/type",
            ),
        ] {
            match schema(written) {
                Err(Error::UnsupportedConstruct { path, .. }) => assert_eq!(path, at, "{written}"),
                other => panic!("`{written}` must be rejected, got {other:?}"),
            }
        }
    }

    /// A `$ref` to one of the document's own components that admits `null`
    /// admits `null` as a member of a union.
    #[test]
    fn a_reference_to_a_nullable_component_admits_null() {
        let document = |s: &str| {
            return format!(
                "openapi: 3.1.0\ncomponents:\n  schemas:\n    Text: {{type: [string, 'null']}}\n    Name: {{type: string}}\n    Alias: {{$ref: '#/components/schemas/Text'}}\n    Coded: {{type: [string, 'null'], enum: [x]}}\n    Loop: {{$ref: '#/components/schemas/Loop'}}\n    S: {s}\n"
            );
        };
        let rejected = translated(&document(
            "{oneOf: [{$ref: '#/components/schemas/Text'}, {type: 'null'}]}",
        ));
        assert!(
            matches!(rejected, Err(Error::UnsupportedConstruct { ref path, .. }) if path == "/components/schemas/S/oneOf"),
            "{rejected:?}"
        );
        let rejected = translated(&document(
            "{oneOf: [{$ref: '#/components/schemas/Alias'}, {type: 'null'}]}",
        ));
        assert!(
            matches!(rejected, Err(Error::UnsupportedConstruct { ref path, .. }) if path == "/components/schemas/S/oneOf"),
            "an alias of a nullable component admits `null`: {rejected:?}"
        );
        for kept_out in ["Coded", "Loop"] {
            let value = translated(&document(&format!(
                "{{oneOf: [{{$ref: '#/components/schemas/{kept_out}'}}, {{type: 'null'}}]}}"
            )))
            .expect("translate");
            assert_eq!(
                value["components"]["schemas"]["S"],
                yaml(&format!(
                    "{{nullable: true, allOf: [{{$ref: '#/components/schemas/{kept_out}'}}]}}"
                )),
                "{kept_out}"
            );
        }
        let beside = Beside(vec![(
            "common.yaml",
            "openapi: 3.1.0\ncomponents:\n  schemas:\n    Text: {$ref: '#/components/schemas/Inner'}\n    Inner: {type: [string, 'null']}\n",
        )]);
        let rejected = translated_beside(
            &document("{oneOf: [{$ref: 'common.yaml#/components/schemas/Text'}, {type: 'null'}]}"),
            &beside,
        );
        assert!(
            matches!(rejected, Err(Error::UnsupportedConstruct { ref path, .. }) if path == "/components/schemas/S/oneOf"),
            "a component of another document admits `null`: {rejected:?}"
        );
        // In a 3.0 document a `$ref` replaces the keys beside it.
        let legacy = Beside(vec![(
            "old.yaml",
            "openapi: 3.0.3\ncomponents:\n  schemas:\n    Named: {$ref: '#/components/schemas/Name', nullable: true}\n    Coded: {$ref: '#/components/schemas/Text', enum: [x]}\n    Name: {type: string}\n    Text: {type: string, nullable: true}\n",
        )]);
        let value = translated_beside(
            &document("{oneOf: [{$ref: 'old.yaml#/components/schemas/Named'}, {type: 'null'}]}"),
            &legacy,
        )
        .expect("translate");
        assert_eq!(value["components"]["schemas"]["S"]["nullable"], Value::Bool(true));
        let rejected = translated_beside(
            &document("{oneOf: [{$ref: 'old.yaml#/components/schemas/Coded'}, {type: 'null'}]}"),
            &legacy,
        );
        assert!(
            matches!(rejected, Err(Error::UnsupportedConstruct { ref path, .. }) if path == "/components/schemas/S/oneOf"),
            "a 3.0 `$ref` ignores the `enum` beside it: {rejected:?}"
        );
        let value = translated(&document(
            "{oneOf: [{$ref: '#/components/schemas/Name'}, {type: 'null'}]}",
        ))
        .expect("translate");
        assert_eq!(
            value["components"]["schemas"]["S"],
            yaml("{nullable: true, allOf: [{$ref: '#/components/schemas/Name'}]}")
        );
        let value = translated(&document(
            "{anyOf: [{$ref: '#/components/schemas/Text'}, {type: 'null'}]}",
        ))
        .expect("translate");
        assert_eq!(
            value["components"]["schemas"]["S"],
            yaml("{nullable: true, allOf: [{$ref: '#/components/schemas/Text'}]}")
        );
    }

    /// A union reads its members as the document writes them, keeps `null`
    /// out of the schema that holds it when it keeps `null` out, and leaves a
    /// malformed `allOf` beside a `$ref` for the inspection.
    #[test]
    fn a_union_reads_null_as_written() {
        let value =
            schema("{oneOf: [{x-rust-type: String, type: [string, 'null'], allOf: [{type: string}]}, {type: 'null'}]}")
                .expect("translate");
        assert_eq!(value["nullable"], Value::Bool(true), "{value:?}");
        let value = schema("{type: [string, 'null'], oneOf: [{type: string}, {type: 'null'}, {type: 'null'}]}")
            .expect("translate");
        assert_eq!(value["nullable"], Value::Null, "{value:?}");
        assert_eq!(value["type"], Value::from("string"));
        let value = schema("{$ref: '#/components/schemas/T', allOf: {}}").expect("translate");
        assert_eq!(value, yaml("{$ref: '#/components/schemas/T', allOf: {}}"));
    }

    /// A union whose nullability rests on a chain of `$ref`s longer than the
    /// loader follows is rejected, and the translation ends.
    #[test]
    fn a_long_chain_of_references_ends() {
        let length = crate::loader::MAX_REF_DEPTH.saturating_mul(4);
        let mut document = String::from("openapi: 3.1.0\ncomponents:\n  schemas:\n");
        for link in 0..length {
            document.push_str(&format!(
                "    A{link}: {{$ref: '#/components/schemas/A{}'}}\n",
                link.saturating_add(1)
            ));
        }
        document.push_str(&format!("    A{length}: {{type: [string, 'null']}}\n"));
        document.push_str("    S: {oneOf: [{$ref: '#/components/schemas/A0'}, {type: 'null'}]}\n");
        let rejected = translated(&document);
        assert!(
            matches!(rejected, Err(Error::UnsupportedConstruct { ref path, .. }) if path == "/components/schemas/S/oneOf"),
            "{rejected:?}"
        );
    }

    /// A `$ref` read as cut short by the chain that reached it is read again
    /// from where a later union names it. The union the long chain reached
    /// is rejected, since a member past its end may admit `null`.
    #[test]
    fn a_reference_cut_short_is_not_remembered() {
        let length = crate::loader::MAX_REF_DEPTH.saturating_add(4);
        let mut document = String::from("openapi: 3.1.0\ncomponents:\n  schemas:\n");
        for link in 0..length {
            document.push_str(&format!(
                "    A{link}: {{anyOf: [{{$ref: '#/components/schemas/A{}'}}, {{type: integer}}]}}\n",
                link.saturating_add(1)
            ));
        }
        document.push_str(&format!("    A{length}: {{type: [string, 'null']}}\n"));
        document.push_str("    S: {oneOf: [{$ref: '#/components/schemas/A0'}, {type: 'null'}]}\n");
        let deep = crate::loader::MAX_REF_DEPTH.saturating_sub(1);
        document.push_str(&format!(
            "    T: {{oneOf: [{{$ref: '#/components/schemas/A{deep}'}}, {{type: 'null'}}]}}\n"
        ));
        let paths: Vec<String> = match translated(&document) {
            Err(Error::Validation { problems }) => problems
                .iter()
                .filter_map(|problem| {
                    return match problem {
                        Error::UnsupportedConstruct { path, .. } => Some(path.clone()),
                        _ => None,
                    };
                })
                .collect(),
            other => panic!("expected two problems, got {other:?}"),
        };
        assert_eq!(paths, ["/components/schemas/S/oneOf", "/components/schemas/T/oneOf"]);
    }

    /// The keys beside a `$ref` to a parameter, a body, or a response are
    /// ignored, so nothing there is translated or rejected.
    #[test]
    fn the_siblings_of_a_reference_object_are_left_alone() {
        let value = translated(
            "openapi: 3.1.0\ncomponents:\n  parameters:\n    P: {$ref: '#/components/parameters/Q', schema: {type: [string, integer]}}\n",
        )
        .expect("translate");
        assert_eq!(
            value["components"]["parameters"]["P"]["schema"],
            yaml("{type: [string, integer]}")
        );
    }

    /// Each reshape records where it moved a node, so a pointer into the
    /// translated document leads back to the node the document wrote.
    #[test]
    fn reshapes_record_where_the_document_wrote_each_node() {
        let mut value = yaml(
            "openapi: 3.1.0\ncomponents:\n  schemas:\n    S:\n      anyOf:\n        - type: 'null'\n        - $ref: '#/components/schemas/T'\n          allOf: [{type: object}, {contains: {}}]\n    U: {oneOf: [{type: 'null'}, {type: string}, {type: integer}]}\n    V: {const: on}\n    W: {$ref: '#/components/schemas/T', properties: {a: {type: string}}}\n",
        );
        let moves = translate("spec.yaml", &mut value, &Beside(Vec::new())).expect("translate");
        let schemas = "/components/schemas";
        for (now, written) in [
            ("S/allOf/0", "S/anyOf/1"),
            ("S/allOf/0/$ref", "S/anyOf/1/$ref"),
            ("S/allOf/2/contains", "S/anyOf/1/allOf/1/contains"),
            ("S/nullable", "S/nullable"),
            ("U/oneOf/0", "U/oneOf/1"),
            ("U/oneOf/1/type", "U/oneOf/2/type"),
            ("V/enum/0", "V/const/0"),
            ("W/allOf/0/$ref", "W/$ref"),
            ("W/allOf/1/properties/a", "W/properties/a"),
        ] {
            assert_eq!(
                moves.written(&format!("{schemas}/{now}")),
                format!("{schemas}/{written}"),
                "{now}"
            );
        }
        assert_eq!(value["components"]["schemas"]["S"]["allOf"][2], yaml("{contains: {}}"));
    }

    /// Every problem of one document is reported together.
    #[test]
    fn problems_are_reported_together() {
        let result = schema("{properties: {a: {type: [string, integer]}, b: {type: string, nullable: true}}}");
        match result {
            Err(Error::Validation { problems }) => assert_eq!(problems.len(), 2),
            other => panic!("expected two problems, got {other:?}"),
        }
    }

    #[test]
    fn document_rules_become_their_3_0_form() {
        let value = translated(
            "openapi: 3.1.1\njsonSchemaDialect: 'https://spec.openapis.org/oas/3.1/dialect/base'\ncomponents:\n  parameters:\n    P: {$ref: '#/components/parameters/Q', summary: s, description: d}\n",
        )
        .expect("translate");
        assert_eq!(value["paths"], yaml("{}"));
        assert!(value.get("jsonSchemaDialect").is_none());
        assert_eq!(
            value["components"]["parameters"]["P"],
            yaml("{$ref: '#/components/parameters/Q'}")
        );

        let value = translated("openapi: 3.1.0\npaths:\n  /a:\n    get: {operationId: a}\n").expect("translate");
        assert_eq!(value["paths"]["/a"]["get"]["responses"], yaml("{}"));
    }

    /// A schema below an operation, a parameter, a header, and a callback is
    /// translated like a component schema.
    #[test]
    fn schemas_are_translated_wherever_the_document_writes_them() {
        let value = translated(
            "openapi: 3.1.0\npaths:\n  /a:\n    parameters:\n      - {name: p, in: query, schema: {type: [integer, 'null']}}\n    post:\n      requestBody:\n        content:\n          application/json:\n            schema: {const: x}\n      responses:\n        200:\n          description: ok\n          headers:\n            H: {schema: {type: integer, exclusiveMaximum: 3}}\n      callbacks:\n        c:\n          '{$request.body#/url}':\n            post:\n              requestBody:\n                content:\n                  application/json:\n                    schema: {type: [string, 'null']}\n",
        )
        .expect("translate");
        let item = &value["paths"]["/a"];
        assert_eq!(item["parameters"][0]["schema"], yaml("{type: integer, nullable: true}"));
        let operation = &item["post"];
        assert_eq!(
            operation["requestBody"]["content"]["application/json"]["schema"],
            yaml("{type: string, enum: [x]}")
        );
        assert_eq!(
            operation["responses"][200]["headers"]["H"]["schema"],
            yaml("{type: integer, exclusiveMaximum: true, maximum: 3}")
        );
        let callback = &operation["callbacks"]["c"]["{$request.body#/url}"]["post"];
        assert_eq!(
            callback["requestBody"]["content"]["application/json"]["schema"],
            yaml("{type: string, nullable: true}")
        );
    }

    /// The payloads of `example`, `default`, and `enum` are data, and a
    /// property named like a keyword is a name, so neither is rewritten.
    #[test]
    fn data_and_property_names_are_left_alone() {
        let written = "{type: object, properties: {type: {type: string}, const: {type: string}}, example: {type: [a, b], const: 1}, default: {nullable: true}}";
        assert_eq!(schema(written).expect(written), yaml(written));
    }

    #[test]
    fn other_schema_dialects_and_mutual_tls_are_rejected() {
        for (document, at) in [
            (
                "openapi: 3.1.0\njsonSchemaDialect: 'https://example.com/dialect'\n",
                "/jsonSchemaDialect",
            ),
            (
                "openapi: 3.1.0\njsonSchemaDialect: 'https://spec.openapis.org/oas/3.1/dialect/custom'\n",
                "/jsonSchemaDialect",
            ),
            (
                "openapi: 3.1.0\ncomponents:\n  securitySchemes:\n    tls: {type: mutualTLS}\n",
                "/components/securitySchemes/tls/type",
            ),
        ] {
            match translated(document) {
                Err(Error::UnsupportedConstruct { path, .. }) => assert_eq!(path, at, "{document}"),
                other => panic!("`{document}` must be rejected, got {other:?}"),
            }
        }
        for dialect in [
            "https://spec.openapis.org/oas/3.1/dialect/base",
            "https://spec.openapis.org/oas/3.1/dialect/2024-11-10",
            "https://json-schema.org/draft/2020-12/schema",
        ] {
            let document = format!("openapi: 3.1.0\njsonSchemaDialect: '{dialect}'\n");
            assert!(translated(&document).is_ok(), "{dialect}");
        }
    }
}
