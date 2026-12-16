//! The translation of an OpenAPI 3.1 document into its OpenAPI 3.0 form.
//!
//! OpenAPI 3.1 differs from 3.0 in its schemas, which are JSON Schema
//! 2020-12, and in a few document rules. Each rule below either rewrites a
//! construct as the 3.0 construct that means the same, or rejects it:
//!
//! | 3.1                                      | 3.0                                   |
//! | ---------------------------------------- | ------------------------------------- |
//! | `type: [T, "null"]`                      | `type: T`, `nullable: true`           |
//! | `oneOf`/`anyOf` with a `type: "null"` member | the other members, `nullable: true`; one member left becomes `allOf: [member]` |
//! | `const: v`                               | `enum: [v]`                           |
//! | `exclusiveMinimum: n`                    | `minimum: n`, `exclusiveMinimum: true` |
//! | `$ref` beside keywords                   | `allOf: [{$ref}]` beside the keywords |
//! | a `true` schema                          | `{}`                                  |
//! | `contentEncoding: base64`                | `format: byte`                        |
//! | `contentMediaType` with no `type`        | `type: string`, `format: binary`      |
//! | no `paths`, an operation with no `responses` | `paths: {}`, `responses: {}`      |
//!
//! 3.1 removed `nullable` and the boolean `exclusiveMinimum` and
//! `exclusiveMaximum`. A JSON Schema validator ignores the first and rejects
//! the second, so a document that keeps either reads differently under 3.1
//! than its author meant, and the translation rejects it rather than guess.
//!
//! A construct with no 3.0 form is rejected here when the translation finds
//! it, such as a schema of two types. A keyword that 3.0 lacks and the
//! generator does not read is left in place, and the inspection reports it
//! from its row in [`crate::catalogue`].

use std::cmp::Ordering;

use serde_yaml::Mapping;
use serde_yaml::Value;

use crate::catalogue;
use crate::catalogue::Context;
use crate::catalogue::Handling;
use crate::catalogue::Slot;
use crate::diagnostic::pointer;
use crate::dialect::Dialect;
use crate::error::Error;
use crate::error::Result;
use crate::lower::validate::Diagnostics;

/// The schema dialects a 3.1 document may declare: the OpenAPI base dialect,
/// under the identifier each 3.1 release gives it, and plain JSON Schema
/// 2020-12, of which the base dialect only adds annotations.
const SCHEMA_DIALECTS: [&str; 2] = [
    "https://spec.openapis.org/oas/3.1/dialect/",
    "https://json-schema.org/draft/2020-12/schema",
];

/// The type name that admits only `null`.
const NULL: &str = "null";

/// The keys a schema that admits only `null` may write beside its type and
/// still read as the null member of a nullable union.
const NULL_MEMBER_ANNOTATIONS: [&str; 4] = ["description", "title", "$comment", "examples"];

/// The keys beside a non-schema `$ref` that 3.1 defines. Each overrides the
/// documentation of the referenced component, and the generator emits no
/// documentation of a referenced parameter, body, or response.
const REFERENCE_ANNOTATIONS: [&str; 2] = ["summary", "description"];

/// The kind of HTTP security scheme that 3.1 adds and the generator cannot
/// check.
const MUTUAL_TLS: &str = "mutualTLS";

/// The extension prefix whose keys the generator ignores.
const GO_EXTENSION: &str = "x-go-";

/// Translate `value`, an OpenAPI 3.1 document, into its 3.0 form in place.
pub(crate) fn translate(document: &str, value: &mut Value) -> Result<()> {
    let mut translation = Translation {
        document,
        problems: Diagnostics::new(),
        replaced: Vec::new(),
    };
    catalogue::walk_mut(value, Dialect::V3_1, &mut |slot, node| {
        translation.visit(slot, node);
    });
    return translation.problems.into_result();
}

/// The state of one translation: what it found that has no 3.0 form, and
/// where a custom type replaces the schema.
struct Translation<'a> {
    document: &'a str,
    problems: Diagnostics,
    /// The paths of the schemas that carry `x-rust-type`. The custom type
    /// reads everything at and below such a schema, so a construct there with
    /// no 3.0 form generates nothing and is dropped rather than rejected.
    replaced: Vec<String>,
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
            return SCHEMA_DIALECTS
                .iter()
                .any(|dialect| return uri == *dialect || (dialect.ends_with('/') && uri.starts_with(dialect)));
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
        if mapping.contains_key("x-rust-type") {
            self.replaced.push(path.to_owned());
        }
        let replaced = self.is_replaced(path);
        self.removed_keywords(path, mapping);
        if let Some(declared) = mapping.remove("$schema") {
            self.schema_dialect(&pointer(path, "$schema"), &declared);
        }
        wrap_reference(mapping);
        self.types(path, mapping, replaced);
        self.null_members(path, mapping, replaced);
        self.constant(path, mapping);
        exclusive_bounds(mapping);
        content(mapping);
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

    /// Rewrite a list of types as one type plus `nullable`.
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
        let nullable = names.iter().any(|name| return name == NULL);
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
            _ if replaced => {
                mapping.remove("type");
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
    /// One member left is the value that may be null, which 3.0 writes as a
    /// one-member `allOf` beside `nullable`. Two or more stay a union, which
    /// 3.0 makes nullable the same way.
    fn null_members(&mut self, path: &str, mapping: &mut Mapping, replaced: bool) {
        for key in ["oneOf", "anyOf"] {
            let Some(Value::Sequence(members)) = mapping.get_mut(key) else {
                continue;
            };
            let before = members.len();
            members.retain(|member| return !is_null_member(member));
            if members.len() == before {
                continue;
            }
            mapping.insert(Value::from("nullable"), Value::Bool(true));
            let left = mapping.get(key).and_then(Value::as_sequence).map_or(0, Vec::len);
            match left {
                0 if replaced => {
                    mapping.remove(key);
                }
                0 => self.reject_null_only(&pointer(path, key)),
                1 if mapping.contains_key("allOf") => {
                    self.reject(
                        &pointer(path, key),
                        format!("a `{key}` of one value and `null` beside an `allOf` has no 3.0 form"),
                        format!("Move the members of the `allOf` into the member of the `{key}` that is not `null`."),
                    );
                }
                1 => {
                    if let Some(members) = mapping.remove(key) {
                        mapping.insert(Value::from("allOf"), lone_all_of(members));
                    }
                }
                _ => {}
            }
        }
    }

    /// Rewrite `const` as the one-value `enum` that means the same.
    ///
    /// A `const` admits one value, so it admits only that value's type. A
    /// schema that writes no `type` takes it from the value, which 3.1
    /// documents leave out and the generator needs to emit an enum.
    fn constant(&mut self, path: &str, mapping: &mut Mapping) {
        let Some(value) = mapping.remove("const") else {
            return;
        };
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
    }
}

/// The members of the `allOf` that a nullable union of one member becomes.
///
/// A member that is an `allOf` and nothing else gives its own members, so
/// `anyOf: [{allOf: [A, B]}, {type: "null"}]` becomes `allOf: [A, B]` beside
/// `nullable`, the form 3.0 gives a nullable composition. An `allOf` of one
/// `allOf` admits what the inner one admits, so nothing changes but the depth.
fn lone_all_of(members: Value) -> Value {
    let lone = members.as_sequence().and_then(|members| {
        let [member] = members.as_slice() else {
            return None;
        };
        let mapping = member.as_mapping()?;
        return (mapping.len() == 1)
            .then(|| return mapping.get("allOf"))
            .flatten()
            .cloned();
    });
    return match lone {
        Some(inner @ Value::Sequence(_)) => inner,
        _ => members,
    };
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
                    .is_some_and(|values| return values.iter().all(Value::is_null)) =>
            {
                admits_null = true;
            }
            _ if NULL_MEMBER_ANNOTATIONS.contains(&key) => {}
            _ => return false,
        }
    }
    return admits_null;
}

/// Move a `$ref` that sits beside other keywords into a one-member `allOf`.
///
/// In 3.1 a `$ref` applies beside the keywords around it, and in 3.0 it
/// replaces them. The one-member `allOf` is how 3.0 writes the 3.1 meaning. A
/// keyword that only documents, or an `x-go-` key the generator ignores, needs
/// no wrapper, and is dropped from a `$ref` that has nothing else beside it.
fn wrap_reference(mapping: &mut Mapping) {
    let Some(reference) = mapping.get("$ref").cloned() else {
        return;
    };
    let documents_only = |key: &Value| {
        let Some(key) = key.as_str() else {
            return false;
        };
        if key == "$ref" || key.starts_with(GO_EXTENSION) {
            return true;
        }
        return catalogue::field(Context::Schema, Dialect::V3_1, key)
            .is_some_and(|field| return matches!(field.handling, Handling::Annotation));
    };
    if mapping.keys().all(documents_only) {
        mapping.retain(|key, _| return key.as_str() == Some("$ref"));
        return;
    }
    mapping.remove("$ref");
    let mut member = Mapping::new();
    member.insert(Value::from("$ref"), reference);
    let member = Value::Mapping(member);
    match mapping.get_mut("allOf") {
        Some(Value::Sequence(members)) => members.insert(0, member),
        _ => {
            mapping.insert(Value::from("allOf"), Value::Sequence(vec![member]));
        }
    }
}

/// Rewrite a numeric `exclusiveMinimum` or `exclusiveMaximum` as the 3.0 pair
/// of a bound and a flag.
///
/// JSON Schema applies both bounds when a schema writes both, and only the
/// tighter one decides. 3.0 has one bound per side, so the tighter one stays.
/// An inclusive bound at the same value is the looser of the two.
fn exclusive_bounds(mapping: &mut Mapping) {
    for (exclusive, inclusive, tighter) in [
        ("exclusiveMinimum", "minimum", Ordering::Greater),
        ("exclusiveMaximum", "maximum", Ordering::Less),
    ] {
        let Some(Value::Number(bound)) = mapping.get(exclusive).cloned() else {
            continue;
        };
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
fn content(mapping: &mut Mapping) {
    let format = mapping.get("format").and_then(Value::as_str);
    let encoding = mapping.get("contentEncoding").and_then(Value::as_str);
    if encoding == Some("base64") && format.is_none_or(|format| return format == "byte") {
        mapping.remove("contentEncoding");
        mapping.insert(Value::from("format"), Value::from("byte"));
        return;
    }
    let raw = mapping.contains_key("contentMediaType")
        && !mapping.contains_key("contentEncoding")
        && !mapping.contains_key("type")
        && format.is_none_or(|format| return format == "binary");
    if raw {
        mapping.insert(Value::from("type"), Value::from("string"));
        mapping.insert(Value::from("format"), Value::from("binary"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translated(yaml: &str) -> Result<Value> {
        let mut value: Value = serde_yaml::from_str(yaml).expect("parse YAML");
        translate("spec.yaml", &mut value)?;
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
            ("{const: a, enum: [a, b]}", "/components/schemas/S/const"),
            ("{oneOf: [{type: 'null'}]}", "/components/schemas/S/oneOf"),
            (
                "{allOf: [{type: object}], anyOf: [{type: string}, {type: 'null'}]}",
                "/components/schemas/S/anyOf",
            ),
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
        ] {
            match schema(written) {
                Err(Error::UnsupportedConstruct { path, .. }) => assert_eq!(path, at, "{written}"),
                other => panic!("`{written}` must be rejected, got {other:?}"),
            }
        }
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
                "openapi: 3.1.0\ncomponents:\n  securitySchemes:\n    tls: {type: mutualTLS}\n",
                "/components/securitySchemes/tls/type",
            ),
        ] {
            match translated(document) {
                Err(Error::UnsupportedConstruct { path, .. }) => assert_eq!(path, at, "{document}"),
                other => panic!("`{document}` must be rejected, got {other:?}"),
            }
        }
    }
}
