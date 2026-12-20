//! The keys of every OpenAPI object the generator knows, per OpenAPI version.
//!
//! The catalogue is the one description of the shape of a document. The
//! inspection in [`crate::coverage`] checks a document against it, and the
//! translation in [`crate::dialect`] walks a document by it to find the
//! schemas and objects a version writes differently.
//!
//! Each row names the first version that defines its key. A version that adds
//! keys adds rows, and every earlier version still reads the key as unknown.
//! A key that a later version removes keeps its row: the translation of that
//! later version rejects the key before the inspection reads it.

use serde_yaml::Value;

use crate::diagnostic::pointer;
use crate::dialect::Dialect;

/// The deepest nesting a walk enters. The inspection reports a deeper document.
pub(crate) const MAX_DEPTH: usize = 128;

macro_rules! catalogue {
    ($context:expr; $($pattern:pat => $fields:expr),* $(,)?) => {
        match $context {
            $($pattern => const { $fields },)*
        }
    };
}

/// The kind of OpenAPI object a node of the document holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Context {
    Document,
    Info,
    Contact,
    License,
    Server,
    ServerVariable,
    Paths,
    PathItem,
    Operation,
    Components,
    Schema,
    PropertySchema,
    Parameter,
    Header,
    RequestBody,
    Responses,
    Response,
    MediaType,
    Encoding,
    Example,
    Link,
    Callback,
    SecurityScheme,
    OAuthFlows,
    OAuthFlow,
    ExternalDocs,
    Tag,
    Discriminator,
    Xml,
}

/// What a key holds, and so how a walk enters it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Traversal {
    /// A value the walk does not enter.
    Literal,
    /// A schema, or a boolean in its place.
    SchemaOrBool,
    /// One object.
    Object(Context),
    /// A map of named objects.
    Map(Context),
    /// A list of objects.
    Array(Context),
}

/// What the generator does with a key.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Handling {
    /// The generator reads the key.
    Read,
    /// The key documents the API and has no generated representation.
    Annotation,
    /// The key is valid and the generator does not implement it, so the
    /// inspection warns and the run goes on.
    Unsupported(&'static str),
    /// The key changes the shape of the value in a way the generator cannot
    /// represent, so the inspection reports an error.
    Rejected(&'static str),
}

/// One key of an OpenAPI object.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Field {
    pub(crate) name: &'static str,
    pub(crate) traversal: Traversal,
    pub(crate) handling: Handling,
    /// The first OpenAPI version that defines the key.
    pub(crate) since: Dialect,
}

impl Field {
    /// The same key, defined from `dialect` on.
    const fn since(self, dialect: Dialect) -> Self {
        return Field { since: dialect, ..self };
    }

    /// Whether a document of `dialect` may write the key.
    pub(crate) fn defined_in(&self, dialect: Dialect) -> bool {
        return self.since <= dialect;
    }
}

const fn read(name: &'static str, traversal: Traversal) -> Field {
    return Field {
        name,
        traversal,
        handling: Handling::Read,
        since: Dialect::V3_0,
    };
}

const fn annotation(name: &'static str, traversal: Traversal) -> Field {
    return Field {
        name,
        traversal,
        handling: Handling::Annotation,
        since: Dialect::V3_0,
    };
}

const fn unsupported(name: &'static str, traversal: Traversal, reason: &'static str) -> Field {
    return Field {
        name,
        traversal,
        handling: Handling::Unsupported(reason),
        since: Dialect::V3_0,
    };
}

const fn rejected(name: &'static str, traversal: Traversal, reason: &'static str) -> Field {
    return Field {
        name,
        traversal,
        handling: Handling::Rejected(reason),
        since: Dialect::V3_0,
    };
}

/// Every key of `context`, in every version.
pub(crate) fn fields(context: Context) -> &'static [Field] {
    use Context::*;
    use Dialect::V3_1;
    use Traversal::*;

    return catalogue! { context;
        Document => &[
            read("openapi", Literal),
            annotation("info", Object(Info)),
            read("jsonSchemaDialect", Literal).since(V3_1),
            read("servers", Array(Server)),
            read("paths", Object(Paths)),
            read("components", Object(Components)),
            read("security", Literal),
            annotation("tags", Array(Tag)),
            annotation("externalDocs", Object(ExternalDocs)),
        ],
        Info => &[
            annotation("title", Literal),
            annotation("summary", Literal).since(V3_1),
            annotation("description", Literal),
            annotation("termsOfService", Literal),
            annotation("contact", Object(Contact)),
            annotation("license", Object(License)),
            annotation("version", Literal),
        ],
        Contact => &[
            annotation("name", Literal),
            annotation("url", Literal),
            annotation("email", Literal),
        ],
        License => &[
            annotation("name", Literal),
            annotation("identifier", Literal).since(V3_1),
            annotation("url", Literal),
        ],
        Server => &[
            read("url", Literal),
            read("description", Literal),
            read("variables", Map(ServerVariable)),
        ],
        ServerVariable => &[
            read("enum", Literal),
            read("default", Literal),
            read("description", Literal),
        ],
        PathItem => &[
            annotation("summary", Literal),
            annotation("description", Literal),
            read("get", Object(Operation)),
            read("put", Object(Operation)),
            read("post", Object(Operation)),
            read("delete", Object(Operation)),
            read("options", Object(Operation)),
            read("head", Object(Operation)),
            read("patch", Object(Operation)),
            read("trace", Object(Operation)),
            unsupported("servers", Array(Server), "path-level server overrides are not implemented"),
            read("parameters", Array(Parameter)),
        ],
        Operation => &[
            read("tags", Literal),
            read("summary", Literal),
            read("description", Literal),
            annotation("externalDocs", Object(ExternalDocs)),
            read("operationId", Literal),
            read("parameters", Array(Parameter)),
            read("requestBody", Object(RequestBody)),
            read("responses", Object(Responses)),
            unsupported("callbacks", Map(Callback), "callback operations are not generated"),
            unsupported("deprecated", Literal, "operation deprecation is not emitted"),
            read("security", Literal),
            unsupported("servers", Array(Server), "operation-level server overrides are not implemented"),
        ],
        Components => &[
            read("schemas", Map(Schema)),
            read("responses", Map(Response)),
            read("parameters", Map(Parameter)),
            annotation("examples", Map(Example)),
            read("requestBodies", Map(RequestBody)),
            read("headers", Map(Header)),
            read("securitySchemes", Map(SecurityScheme)),
            unsupported("links", Map(Link), "response links are not generated"),
            unsupported("callbacks", Map(Callback), "callback operations are not generated"),
            unsupported(
                "pathItems",
                Map(PathItem),
                "reusable path items are not generated, and a path-item `$ref` is rejected",
            )
            .since(V3_1),
        ],
        Schema | PropertySchema => &[
            annotation("title", Literal),
            read("multipleOf", Literal),
            read("maximum", Literal),
            read("exclusiveMaximum", Literal),
            read("minimum", Literal),
            read("exclusiveMinimum", Literal),
            read("maxLength", Literal),
            read("minLength", Literal),
            read("pattern", Literal),
            read("maxItems", Literal),
            read("minItems", Literal),
            read("uniqueItems", Literal),
            read("maxProperties", Literal),
            read("minProperties", Literal),
            read("required", Literal),
            read("enum", Literal),
            read("type", Literal),
            read("allOf", Array(Schema)),
            read("oneOf", Array(Schema)),
            read("anyOf", Array(Schema)),
            read("not", Object(Schema)),
            read("items", Object(Schema)),
            read("properties", Map(PropertySchema)),
            read("additionalProperties", SchemaOrBool),
            read("description", Literal),
            read("format", Literal),
            read("default", Literal),
            read("nullable", Literal),
            read("discriminator", Object(Discriminator)),
            read("readOnly", Literal),
            read("writeOnly", Literal),
            unsupported("xml", Object(Xml), "XML serialization is not implemented"),
            annotation("externalDocs", Object(ExternalDocs)),
            annotation("example", Literal),
            read("deprecated", Literal),
            // OpenAPI 3.1 schemas are JSON Schema 2020-12. The translation of
            // a 3.1 document rewrites the keys it reads as their 3.0 form, so
            // the inspection meets them only in a 3.0 document, which may not
            // write them.
            read("const", Literal).since(V3_1),
            read("$schema", Literal).since(V3_1),
            annotation("examples", Literal).since(V3_1),
            annotation("$comment", Literal).since(V3_1),
            annotation("contentMediaType", Literal).since(V3_1),
            annotation("contentSchema", Object(Schema)).since(V3_1),
            unsupported(
                "contentEncoding",
                Literal,
                "only `base64` content is decoded, and other encodings are read as the encoded text",
            )
            .since(V3_1),
            unsupported(
                "$defs",
                Map(Schema),
                "schema-local definitions are not generated, and a `$ref` into them is rejected",
            )
            .since(V3_1),
            unsupported("$anchor", Literal, "anchors are not resolved, and a `$ref` to one is rejected").since(V3_1),
            unsupported("contains", Object(Schema), "`contains` is not enforced").since(V3_1),
            unsupported("minContains", Literal, "`minContains` is not enforced").since(V3_1),
            unsupported("maxContains", Literal, "`maxContains` is not enforced").since(V3_1),
            unsupported("propertyNames", Object(Schema), "`propertyNames` is not enforced").since(V3_1),
            unsupported("dependentRequired", Literal, "`dependentRequired` is not enforced").since(V3_1),
            unsupported("unevaluatedItems", SchemaOrBool, "`unevaluatedItems` is not enforced").since(V3_1),
            unsupported(
                "unevaluatedProperties",
                SchemaOrBool,
                "`unevaluatedProperties` is not enforced",
            )
            .since(V3_1),
            rejected(
                "prefixItems",
                Array(Schema),
                "a tuple has no generated representation",
            )
            .since(V3_1),
            rejected(
                "patternProperties",
                Map(Schema),
                "properties matched by a pattern have no generated representation",
            )
            .since(V3_1),
            rejected(
                "dependentSchemas",
                Map(Schema),
                "a schema that depends on a present property has no generated representation",
            )
            .since(V3_1),
            rejected("if", Object(Schema), "a conditional schema has no generated representation").since(V3_1),
            rejected("then", Object(Schema), "a conditional schema has no generated representation").since(V3_1),
            rejected("else", Object(Schema), "a conditional schema has no generated representation").since(V3_1),
            rejected(
                "$id",
                Literal,
                "a schema `$id` changes how the `$ref`s inside it resolve, and the generator resolves them against the file",
            )
            .since(V3_1),
            rejected(
                "$dynamicRef",
                Literal,
                "a dynamic reference resolves at validation time and has no generated representation",
            )
            .since(V3_1),
            rejected(
                "$dynamicAnchor",
                Literal,
                "a dynamic anchor resolves at validation time and has no generated representation",
            )
            .since(V3_1),
            rejected(
                "$vocabulary",
                Literal,
                "a vocabulary declaration belongs in a meta-schema and not in an API schema",
            )
            .since(V3_1),
        ],
        Parameter => &[
            read("name", Literal),
            read("in", Literal),
            read("description", Literal),
            read("required", Literal),
            unsupported("deprecated", Literal, "parameter deprecation is not emitted"),
            unsupported("allowEmptyValue", Literal, "allowEmptyValue is not implemented"),
            read("style", Literal),
            read("explode", Literal),
            unsupported("allowReserved", Literal, "allowReserved is not implemented"),
            read("schema", Object(Schema)),
            annotation("example", Literal),
            annotation("examples", Map(Example)),
            read("content", Map(MediaType)),
        ],
        Header => &[
            read("description", Literal),
            read("required", Literal),
            unsupported("deprecated", Literal, "header deprecation is not emitted"),
            unsupported("allowEmptyValue", Literal, "header allowEmptyValue is not implemented"),
            unsupported("allowReserved", Literal, "header allowReserved is not implemented"),
            unsupported("style", Literal, "response-header serialization styles are not implemented"),
            unsupported("explode", Literal, "response-header explode is not implemented"),
            read("schema", Object(Schema)),
            annotation("example", Literal),
            annotation("examples", Map(Example)),
            read("content", Map(MediaType)),
        ],
        RequestBody => &[
            annotation("description", Literal),
            read("content", Map(MediaType)),
            read("required", Literal),
        ],
        Response => &[
            read("description", Literal),
            read("headers", Map(Header)),
            read("content", Map(MediaType)),
            unsupported("links", Map(Link), "response links are not generated"),
        ],
        MediaType => &[
            read("schema", Object(Schema)),
            annotation("example", Literal),
            annotation("examples", Map(Example)),
            unsupported("encoding", Map(Encoding), "per-property body encoding is not implemented"),
        ],
        Encoding => &[
            read("contentType", Literal),
            read("headers", Map(Header)),
            read("style", Literal),
            read("explode", Literal),
            read("allowReserved", Literal),
        ],
        Example => &[
            annotation("summary", Literal),
            annotation("description", Literal),
            annotation("value", Literal),
            annotation("externalValue", Literal),
        ],
        Link => &[
            read("operationRef", Literal),
            read("operationId", Literal),
            read("parameters", Literal),
            read("requestBody", Literal),
            annotation("description", Literal),
            read("server", Object(Server)),
        ],
        SecurityScheme => &[
            read("type", Literal),
            read("description", Literal),
            read("name", Literal),
            read("in", Literal),
            read("scheme", Literal),
            annotation("bearerFormat", Literal),
            read("flows", Object(OAuthFlows)),
            read("openIdConnectUrl", Literal),
        ],
        OAuthFlows => &[
            read("implicit", Object(OAuthFlow)),
            read("password", Object(OAuthFlow)),
            read("clientCredentials", Object(OAuthFlow)),
            read("authorizationCode", Object(OAuthFlow)),
        ],
        OAuthFlow => &[
            read("authorizationUrl", Literal),
            read("tokenUrl", Literal),
            read("refreshUrl", Literal),
            read("scopes", Literal),
        ],
        ExternalDocs => &[annotation("description", Literal), annotation("url", Literal)],
        Tag => &[
            annotation("name", Literal),
            annotation("description", Literal),
            annotation("externalDocs", Object(ExternalDocs)),
        ],
        Discriminator => &[
            unsupported("propertyName", Literal, "discriminator dispatch uses shapes rather than this property"),
            read("mapping", Literal),
        ],
        Xml => &[
            annotation("name", Literal),
            annotation("namespace", Literal),
            annotation("prefix", Literal),
            annotation("attribute", Literal),
            annotation("wrapped", Literal),
        ],
        Paths | Responses | Callback => &[],
    };
}

/// The key `key` of `context`, when a document of `dialect` may write it.
pub(crate) fn field(context: Context, dialect: Dialect, key: &str) -> Option<&'static Field> {
    return fields(context)
        .iter()
        .find(|field| return field.name == key && field.defined_in(dialect));
}

/// The key `key` of `context` as a later version than `dialect` defines it.
///
/// The inspection names that version, so an author who writes a newer key in
/// an older document learns which `openapi:` value the key needs.
pub(crate) fn later_field(context: Context, dialect: Dialect, key: &str) -> Option<&'static Field> {
    return fields(context)
        .iter()
        .find(|field| return field.name == key && !field.defined_in(dialect));
}

/// The object a key of `context` holds when the key is a name the document
/// chooses rather than a fixed field: a route, a status code, or a callback
/// expression.
pub(crate) fn dynamic_child(context: Context, key: &str) -> Option<Context> {
    return match context {
        Context::Paths if key.starts_with('/') => Some(Context::PathItem),
        Context::Responses if response_key(key) => Some(Context::Response),
        Context::Callback => Some(Context::PathItem),
        _ => None,
    };
}

/// Whether `key` names a response: `default`, a status code, or a range such
/// as `4XX`.
pub(crate) fn response_key(key: &str) -> bool {
    if key == "default" {
        return true;
    }
    let mut bytes = key.bytes();
    return matches!(bytes.next(), Some(b'1'..=b'5'))
        && matches!(
            (bytes.next(), bytes.next(), bytes.next()),
            (Some(b'0'..=b'9'), Some(b'0'..=b'9'), None) | (Some(b'X'), Some(b'X'), None)
        );
}

impl Context {
    /// Whether an object of this kind that is a `$ref` ignores the keys
    /// beside it. A schema applies them beside the `$ref`, and a path item
    /// adds them to the one it names; every other Reference Object ignores
    /// them, so no walk enters them.
    pub(crate) fn ignores_reference_siblings(self) -> bool {
        return self.references() && !matches!(self, Self::Schema | Self::PropertySchema | Self::PathItem);
    }

    /// Whether an object of this kind may be a `$ref` in its place.
    pub(crate) fn references(self) -> bool {
        return matches!(
            self,
            Self::Schema
                | Self::PropertySchema
                | Self::PathItem
                | Self::Parameter
                | Self::Header
                | Self::RequestBody
                | Self::Response
                | Self::Example
                | Self::Link
                | Self::SecurityScheme
                | Self::Callback
        );
    }

    /// Whether an object of this kind is a schema.
    pub(crate) fn is_schema(self) -> bool {
        return matches!(self, Self::Schema | Self::PropertySchema);
    }
}

/// Where a walk meets a node.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slot<'a> {
    /// The kind of object the node holds.
    pub(crate) context: Context,
    /// The JSON pointer to the node.
    pub(crate) path: &'a str,
    /// Whether the key that holds the node accepts a boolean in place of a
    /// schema in every version, as `additionalProperties` does.
    pub(crate) boolean: bool,
}

/// When a walk calls its visitor on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Before the walk enters the objects inside the node.
    Enter,
    /// After the walk has left every object inside the node.
    Leave,
}

/// Visit every OpenAPI object of `value` twice, on entering it and on
/// leaving it, and let `visit` change each one in place.
///
/// The walk enters the keys of an object as `visit` left them on
/// [`Step::Enter`], so a key it adds then is entered and a key it removes is
/// not. On [`Step::Leave`] the objects inside are done, and each was reached
/// at the pointer the document gives it, so a change there moves nothing that
/// the walk still reads. The walk enters the keys that a document of
/// `dialect` may write, and the names a document chooses, such as routes and
/// status codes. It never enters an `x-` extension, a literal such as an
/// `example`, or a `$ref`, which it does not follow.
pub(crate) fn walk_mut(value: &mut Value, dialect: Dialect, visit: &mut dyn FnMut(Step, Slot<'_>, &mut Value)) {
    let root = Slot {
        context: Context::Document,
        path: "",
        boolean: false,
    };
    walk_node(value, dialect, root, 0, visit);
}

fn walk_node(
    value: &mut Value,
    dialect: Dialect,
    slot: Slot<'_>,
    depth: usize,
    visit: &mut dyn FnMut(Step, Slot<'_>, &mut Value),
) {
    if depth > MAX_DEPTH {
        return;
    }
    visit(Step::Enter, slot, value);
    walk_children(value, dialect, slot, depth, visit);
    visit(Step::Leave, slot, value);
}

fn walk_children(
    value: &mut Value,
    dialect: Dialect,
    slot: Slot<'_>,
    depth: usize,
    visit: &mut dyn FnMut(Step, Slot<'_>, &mut Value),
) {
    let context = slot.context;
    let Some(mapping) = value.as_mapping_mut() else {
        return;
    };
    if context.ignores_reference_siblings() && mapping.contains_key("$ref") {
        return;
    }
    for (key, child) in mapping.iter_mut() {
        let key = match key {
            Value::String(key) => key.clone(),
            Value::Number(number) if context == Context::Responses => number.to_string(),
            _ => continue,
        };
        if key.starts_with("x-") || (key == "$ref" && context.references()) {
            continue;
        }
        let at = pointer(slot.path, &key);
        if let Some(next) = dynamic_child(context, &key) {
            let next = Slot {
                context: next,
                path: &at,
                boolean: false,
            };
            walk_node(child, dialect, next, depth + 1, visit);
            continue;
        }
        let Some(field) = field(context, dialect, &key) else {
            continue;
        };
        walk_traversal(child, dialect, field.traversal, &at, depth + 1, visit);
    }
}

fn walk_traversal(
    value: &mut Value,
    dialect: Dialect,
    traversal: Traversal,
    path: &str,
    depth: usize,
    visit: &mut dyn FnMut(Step, Slot<'_>, &mut Value),
) {
    match traversal {
        Traversal::Literal => {}
        Traversal::SchemaOrBool => {
            let next = Slot {
                context: Context::Schema,
                path,
                boolean: true,
            };
            walk_node(value, dialect, next, depth, visit);
        }
        Traversal::Object(context) => {
            let next = Slot {
                context,
                path,
                boolean: false,
            };
            walk_node(value, dialect, next, depth, visit);
        }
        Traversal::Map(context) => {
            let Some(mapping) = value.as_mapping_mut() else {
                return;
            };
            for (name, child) in mapping.iter_mut() {
                let Some(name) = name.as_str() else {
                    continue;
                };
                let at = pointer(path, name);
                let next = Slot {
                    context,
                    path: &at,
                    boolean: false,
                };
                walk_node(child, dialect, next, depth, visit);
            }
        }
        Traversal::Array(context) => {
            let Some(sequence) = value.as_sequence_mut() else {
                return;
            };
            for (index, child) in sequence.iter_mut().enumerate() {
                let at = pointer(path, &index.to_string());
                let next = Slot {
                    context,
                    path: &at,
                    boolean: false,
                };
                walk_node(child, dialect, next, depth, visit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key is listed once per object, so the inspection and the walk
    /// cannot read two rows for one key.
    #[test]
    fn each_key_has_one_row_per_object() {
        let contexts = [
            Context::Document,
            Context::Info,
            Context::Contact,
            Context::License,
            Context::Server,
            Context::ServerVariable,
            Context::Paths,
            Context::PathItem,
            Context::Operation,
            Context::Components,
            Context::Schema,
            Context::PropertySchema,
            Context::Parameter,
            Context::Header,
            Context::RequestBody,
            Context::Responses,
            Context::Response,
            Context::MediaType,
            Context::Encoding,
            Context::Example,
            Context::Link,
            Context::Callback,
            Context::SecurityScheme,
            Context::OAuthFlows,
            Context::OAuthFlow,
            Context::ExternalDocs,
            Context::Tag,
            Context::Discriminator,
            Context::Xml,
        ];
        for context in contexts {
            let mut seen = std::collections::BTreeSet::new();
            for field in fields(context) {
                assert!(seen.insert(field.name), "{context:?} lists `{}` twice", field.name);
            }
        }
    }

    /// A key a later version adds is unknown to an earlier one, and the
    /// lookup that names the later version finds it.
    #[test]
    fn a_later_key_is_unknown_to_an_earlier_version() {
        assert!(field(Context::Schema, Dialect::V3_0, "const").is_none());
        assert!(field(Context::Schema, Dialect::V3_1, "const").is_some());
        assert_eq!(
            later_field(Context::Schema, Dialect::V3_0, "const").map(|field| return field.since),
            Some(Dialect::V3_1)
        );
        assert!(later_field(Context::Schema, Dialect::V3_1, "const").is_none());
        assert!(field(Context::Schema, Dialect::V3_1, "nullable").is_some());
    }

    /// The walk enters each object before its children and leaves it after
    /// them, and enters a key that the visit adds on entering.
    #[test]
    fn the_walk_enters_parents_first_and_leaves_them_last() {
        let mut value: Value = serde_yaml::from_str(
            "openapi: 3.1.0\npaths:\n  /a:\n    get:\n      responses:\n        200:\n          description: ok\ncomponents:\n  schemas:\n    A:\n      properties:\n        b: {type: string}\n      example: {properties: {}}\n",
        )
        .expect("parse YAML");
        let mut seen = Vec::new();
        let mut left = Vec::new();
        walk_mut(&mut value, Dialect::V3_1, &mut |step, slot, node| {
            if step == Step::Leave {
                left.push(slot.path.to_owned());
                return;
            }
            seen.push((slot.context, slot.path.to_owned()));
            if slot.path == "/components/schemas/A/properties/b" {
                let mapping = node.as_mapping_mut().expect("a mapping");
                mapping.insert(Value::from("items"), Value::Mapping(serde_yaml::Mapping::new()));
            }
        });
        let paths: Vec<&str> = seen.iter().map(|(_, path)| return path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "",
                "/paths",
                "/paths/~1a",
                "/paths/~1a/get",
                "/paths/~1a/get/responses",
                "/paths/~1a/get/responses/200",
                "/components",
                "/components/schemas/A",
                "/components/schemas/A/properties/b",
                "/components/schemas/A/properties/b/items",
            ]
        );
        assert!(
            seen.iter()
                .any(|(context, path)| return *context == Context::PropertySchema && path.ends_with("/b"))
        );
        assert_eq!(
            left.iter().take(2).map(String::as_str).collect::<Vec<_>>(),
            vec!["/paths/~1a/get/responses/200", "/paths/~1a/get/responses"]
        );
        assert_eq!(left.last().map(String::as_str), Some(""));
        assert_eq!(left.len(), paths.len());
    }
}
