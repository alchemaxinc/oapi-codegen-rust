//! Single source of truth for OpenAPI schema-feature coverage.
//!
//! For every OpenAPI construct the models generator must do exactly one of:
//! generate Rust ([`Status::Supported`]), reject it with a documented error
//! ([`Status::Unsupported`]), recognise but intentionally drop it
//! ([`Status::Ignored`]), or defer it to server/client generation
//! ([`Status::Planned`]). Nothing can be left in the unknown.
//!
//! Two mechanisms enforce this:
//!  1. [`TEST_TABLE`] catalogues every feature and links the testable ones to a
//!     minimal fixture under `tests/fixtures/`. The tests below assert that each
//!     supported fixture matches its generated output, each unsupported fixture
//!     is rejected, and no fixture is left uncatalogued.
//!  2. The [`anchor`] module matches every `openapiv3` schema enum without a
//!     wildcard, so adding a variant upstream fails to compile until it is
//!     handled and catalogued here.
//!
//! A newer OpenAPI version reaches the generator through its 3.0 form, so its
//! rows are the constructs it writes differently, prefixed with its version
//! (`oas31.`). [`PARITY_FIXTURES`] pairs a newer document with the 3.0 document
//! it translates to, and asserts that both generate the same code.

use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

/// How the generator treats an OpenAPI construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Generated to Rust; exercised by a fixture and generated file.
    Supported,
    /// Deliberately rejected with an error; exercised by a fixture.
    Unsupported,
    /// Parsed but intentionally not reflected in the output.
    Ignored,
    /// Belongs to server/client generation, not implemented yet.
    Planned,
}

/// One row of the coverage test table.
struct Feature {
    /// Dotted OpenAPI element path, e.g. `schema.oneOf`.
    element: &'static str,
    /// How the generator handles it.
    status: Status,
    /// Fixture stem under `tests/fixtures` (and generated output under
    /// `tests/generated`) that exercises this feature, when one applies.
    fixture: Option<&'static str>,
}

/// The complete catalogue of OpenAPI schema features and their handling.
const TEST_TABLE: &[Feature] = &[
    Feature {
        element: "schema.anyOf.accessor-collision",
        status: Status::Unsupported,
        fixture: Some("unsupported_union_accessor_collision"),
    },
    Feature {
        element: "schema.union.rust-deserialization",
        status: Status::Supported,
        fixture: Some("union_semantics"),
    },
    Feature {
        element: "schema.union.prelude-names",
        status: Status::Supported,
        fixture: Some("union_prelude_names"),
    },
    // Schema kinds
    Feature {
        element: "schema.type.string",
        status: Status::Supported,
        fixture: Some("primitive_scalars"),
    },
    Feature {
        element: "schema.type.integer",
        status: Status::Supported,
        fixture: Some("primitive_scalars"),
    },
    Feature {
        element: "schema.type.number",
        status: Status::Supported,
        fixture: Some("primitive_scalars"),
    },
    Feature {
        element: "schema.type.boolean",
        status: Status::Supported,
        fixture: Some("primitive_scalars"),
    },
    Feature {
        element: "schema.type.object",
        status: Status::Supported,
        fixture: Some("object_optional_required"),
    },
    Feature {
        element: "schema.type.array",
        status: Status::Supported,
        fixture: Some("array_types"),
    },
    Feature {
        element: "schema.type.string.enum",
        status: Status::Supported,
        fixture: Some("string_enum"),
    },
    Feature {
        element: "schema.type.integer.enum",
        status: Status::Supported,
        fixture: Some("integer_enum"),
    },
    Feature {
        element: "schema.type.integer.enum.duplicate-value",
        status: Status::Unsupported,
        fixture: Some("unsupported_duplicate_enum_value"),
    },
    Feature {
        element: "schema.type.string.enum.duplicate-value",
        status: Status::Unsupported,
        fixture: Some("unsupported_duplicate_string_enum_value"),
    },
    Feature {
        element: "schema.type.integer.enum.out-of-range",
        status: Status::Unsupported,
        fixture: Some("unsupported_enum_value_out_of_range"),
    },
    Feature {
        element: "schema.type.integer.enum.negative-for-unsigned",
        status: Status::Unsupported,
        fixture: Some("unsupported_negative_enum_value_for_unsigned"),
    },
    Feature {
        element: "schema.constraints",
        status: Status::Supported,
        fixture: Some("value_constraints"),
    },
    Feature {
        element: "schema.constraints.pattern.syntax",
        status: Status::Unsupported,
        fixture: Some("unsupported_pattern_syntax"),
    },
    Feature {
        element: "schema.constraints.multipleOf.zero",
        status: Status::Unsupported,
        fixture: Some("unsupported_multiple_of_zero"),
    },
    Feature {
        element: "schema.constraints.bound.out-of-range",
        status: Status::Unsupported,
        fixture: Some("unsupported_bound_out_of_range"),
    },
    Feature {
        element: "schema.constraints.unreachable",
        status: Status::Unsupported,
        fixture: Some("unsupported_constraint_reach"),
    },
    Feature {
        element: "schema.oneOf",
        status: Status::Supported,
        fixture: Some("oneof_untagged"),
    },
    Feature {
        element: "schema.oneOf.variant-naming",
        status: Status::Supported,
        fixture: Some("oneof_variant_naming"),
    },
    Feature {
        element: "schema.oneOf.duplicate-variant-type",
        status: Status::Supported,
        fixture: Some("union_duplicate"),
    },
    Feature {
        element: "schema.oneOf.unnamed-inline-member",
        status: Status::Unsupported,
        fixture: Some("unsupported_unnamed_union_member"),
    },
    Feature {
        element: "schema.oneOf.discriminator",
        status: Status::Supported,
        fixture: Some("oneof_discriminator"),
    },
    Feature {
        element: "schema.anyOf",
        status: Status::Supported,
        fixture: Some("anyof_untagged"),
    },
    Feature {
        element: "schema.allOf",
        status: Status::Supported,
        fixture: Some("allof_merge"),
    },
    Feature {
        element: "schema.any",
        status: Status::Supported,
        fixture: Some("freeform_any"),
    },
    Feature {
        element: "schema.not",
        status: Status::Unsupported,
        fixture: Some("unsupported_not"),
    },
    // String formats
    Feature {
        element: "format.string.none",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.date",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.date-time",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.byte",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.binary",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.password",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.uuid",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    Feature {
        element: "format.string.unknown",
        status: Status::Supported,
        fixture: Some("string_formats"),
    },
    // Integer formats
    Feature {
        element: "format.integer.none",
        status: Status::Supported,
        fixture: Some("integer_formats"),
    },
    Feature {
        element: "format.integer.int32",
        status: Status::Supported,
        fixture: Some("integer_formats"),
    },
    Feature {
        element: "format.integer.int64",
        status: Status::Supported,
        fixture: Some("integer_formats"),
    },
    // Number formats
    Feature {
        element: "format.number.none",
        status: Status::Supported,
        fixture: Some("number_formats"),
    },
    Feature {
        element: "format.number.float",
        status: Status::Supported,
        fixture: Some("number_formats"),
    },
    Feature {
        element: "format.number.double",
        status: Status::Supported,
        fixture: Some("number_formats"),
    },
    // Object features
    Feature {
        element: "object.required",
        status: Status::Supported,
        fixture: Some("object_optional_required"),
    },
    Feature {
        element: "object.optional",
        status: Status::Supported,
        fixture: Some("object_optional_required"),
    },
    Feature {
        element: "object.properties.inlineObject",
        status: Status::Supported,
        fixture: Some("object_nested_inline"),
    },
    Feature {
        element: "object.additionalProperties.schema",
        status: Status::Supported,
        fixture: Some("object_additional_properties"),
    },
    Feature {
        element: "object.additionalProperties.true",
        status: Status::Supported,
        fixture: Some("map_alias"),
    },
    Feature {
        element: "object.additionalProperties.false",
        status: Status::Supported,
        fixture: Some("object_deny_unknown_fields"),
    },
    // References
    Feature {
        element: "schema.$ref.local",
        status: Status::Supported,
        fixture: Some("ref_local"),
    },
    // A `$ref` that leads back to the schema it started from. The generator adds
    // a `Box` so the type has a size.
    Feature {
        element: "schema.$ref.recursive",
        status: Status::Supported,
        fixture: Some("recursive_schema"),
    },
    // The one cycle a `Box` cannot fix, because it holds no struct field and no
    // union variant to put the box on.
    Feature {
        element: "schema.$ref.recursive.alias-only",
        status: Status::Unsupported,
        fixture: Some("unsupported_recursive_alias"),
    },
    // Schema metadata
    Feature {
        element: "meta.description",
        status: Status::Supported,
        fixture: Some("metadata_docs"),
    },
    Feature {
        element: "meta.nullable",
        status: Status::Supported,
        fixture: Some("nullable"),
    },
    Feature {
        element: "meta.nullable.presence-and-direction",
        status: Status::Supported,
        fixture: Some("nullable"),
    },
    Feature {
        element: "meta.title",
        status: Status::Ignored,
        fixture: None,
    },
    Feature {
        element: "meta.default",
        status: Status::Supported,
        fixture: Some("schema_defaults"),
    },
    Feature {
        element: "meta.default.unrepresentable",
        status: Status::Unsupported,
        fixture: Some("unsupported_default_value"),
    },
    Feature {
        element: "meta.deprecated",
        status: Status::Ignored,
        fixture: None,
    },
    Feature {
        element: "meta.readOnly",
        status: Status::Supported,
        fixture: Some("read_write_only"),
    },
    Feature {
        element: "meta.writeOnly",
        status: Status::Supported,
        fixture: Some("read_write_only"),
    },
    Feature {
        element: "meta.readOnly.with.writeOnly",
        status: Status::Unsupported,
        fixture: Some("read_write_only_conflict"),
    },
    Feature {
        element: "meta.example",
        status: Status::Ignored,
        fixture: None,
    },
    Feature {
        element: "meta.externalDocs",
        status: Status::Ignored,
        fixture: None,
    },
    // Extensions
    Feature {
        element: "ext.x-rust-type",
        status: Status::Supported,
        fixture: Some("ext_x_rust_type"),
    },
    Feature {
        element: "ext.x-rust-derive",
        status: Status::Supported,
        fixture: Some("ext_x_rust_derive"),
    },
    Feature {
        element: "ext.x-rust-name",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "ext.x-rust-serde-skip",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "ext.x-order",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "ext.x-enum-varnames",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "ext.x-deprecated-reason",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "ext.x-omitempty",
        status: Status::Supported,
        fixture: Some("ext_vendor_extensions"),
    },
    Feature {
        element: "compose.import-mapping",
        status: Status::Supported,
        fixture: Some("compose_shared"),
    },
    Feature {
        element: "ext.wrong-value-kind",
        status: Status::Unsupported,
        fixture: Some("unsupported_extension_value"),
    },
    Feature {
        element: "ext.x-go-*",
        status: Status::Ignored,
        fixture: None,
    },
    // Naming
    Feature {
        element: "naming.type-collisions",
        status: Status::Supported,
        fixture: Some("type_name_collisions"),
    },
    Feature {
        element: "naming.prelude-value-names",
        status: Status::Supported,
        fixture: Some("prelude_value_names"),
    },
    Feature {
        element: "naming.prelude-type-names",
        status: Status::Unsupported,
        fixture: Some("unsupported_prelude_shadowing"),
    },
    Feature {
        element: "naming.prelude-type-names.target-scoped",
        status: Status::Supported,
        fixture: Some("prelude_result_name"),
    },
    Feature {
        element: "ref.missing-target",
        status: Status::Unsupported,
        fixture: Some("unsupported_missing_schema_ref"),
    },
    // Document-level (server/client generation). The axum server generator now
    // covers a slice of paths/parameters/requestBody/responses; the blocking
    // reqwest client generator additionally covers securitySchemes. Those slices
    // are validated separately by `SERVER_FIXTURES` and `CLIENT_FIXTURES`. The
    // rest remains deferred.
    Feature {
        element: "doc.paths",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.parameters",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.requestBody",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.responses",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.components.securitySchemes",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.servers",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.callbacks",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "doc.links",
        status: Status::Planned,
        fixture: None,
    },
    // Document version and top-level keys. The generator reads the versions in
    // the README's support table, and it rejects any other version rather than
    // reading whatever subset parses.
    Feature {
        element: "doc.openapi.3.0",
        status: Status::Supported,
        fixture: Some("primitive_scalars"),
    },
    Feature {
        element: "doc.openapi.3.1",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "doc.openapi.other",
        status: Status::Unsupported,
        fixture: Some("unsupported_spec_version"),
    },
    // The same rejection, on a document a 3.0 parser cannot read at all. The two
    // fixtures cover the two sides of the gate: one document that would parse as
    // 3.0 and one that would not.
    Feature {
        element: "doc.openapi.other.newer-syntax",
        status: Status::Unsupported,
        fixture: Some("unsupported_spec_version_newer_syntax"),
    },
    // A key of a newer version in an older document is unknown there, and the
    // error names the version that defines it.
    Feature {
        element: "doc.key.newer-version",
        status: Status::Unsupported,
        fixture: Some("unsupported_31_key_in_30_document"),
    },
    Feature {
        element: "doc.webhooks",
        status: Status::Unsupported,
        fixture: Some("unsupported_webhooks"),
    },
    // OpenAPI 3.1. Each row is a construct 3.1 writes differently from 3.0. A
    // supported one is translated into its 3.0 form (see `src/dialect/v3_1.rs`),
    // and the parity fixtures assert that the form generates the same code.
    Feature {
        element: "oas31.doc.paths.optional",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.doc.operation.responses.optional",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.doc.jsonSchemaDialect.base",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.doc.jsonSchemaDialect.other",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_schema_dialect"),
    },
    Feature {
        element: "oas31.doc.info.summary",
        status: Status::Ignored,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.doc.license.identifier",
        status: Status::Ignored,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.doc.reference.summary-description",
        status: Status::Ignored,
        fixture: None,
    },
    Feature {
        element: "oas31.doc.components.pathItems",
        status: Status::Planned,
        fixture: None,
    },
    Feature {
        element: "oas31.securityScheme.mutualTLS",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_mutual_tls"),
    },
    Feature {
        element: "oas31.schema.type.list",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.type.list.null",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.type.list.several",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_multiple_types"),
    },
    Feature {
        element: "oas31.schema.type.null-only",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_null_only"),
    },
    Feature {
        element: "oas31.schema.union.null-member",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.nullable.removed",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_nullable_keyword"),
    },
    Feature {
        element: "oas31.schema.const",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.const.with-enum",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_const_and_enum"),
    },
    Feature {
        element: "oas31.schema.exclusiveBound.number",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.exclusiveBound.boolean",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_boolean_exclusive_bound"),
    },
    Feature {
        element: "oas31.schema.ref.siblings",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.boolean.true",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.boolean.false",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_false_schema"),
    },
    Feature {
        element: "oas31.schema.contentEncoding.base64",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.contentMediaType.raw",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.contentMediaType.text",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.x-rust-type.several-types",
        status: Status::Supported,
        fixture: Some("oas31_schema_keywords"),
    },
    Feature {
        element: "oas31.schema.annotations",
        status: Status::Ignored,
        fixture: Some("oas31_schema_keywords"),
    },
    // Validation keywords that leave the Rust type faithful. The inspection
    // warns that the generated code does not enforce them.
    Feature {
        element: "oas31.schema.validation-only",
        status: Status::Ignored,
        fixture: None,
    },
    // Keywords that change the shape of a value in a way the generator cannot
    // represent: `prefixItems`, `patternProperties`, `dependentSchemas`,
    // `if`/`then`/`else`, and the dynamic and `$id` references.
    Feature {
        element: "oas31.schema.shape-keywords",
        status: Status::Unsupported,
        fixture: Some("oas31_unsupported_prefix_items"),
    },
];

/// Pairs of a document of a newer OpenAPI version and the 3.0 document it
/// translates to, with the configuration both generate under. Each pair must
/// generate the same code, which pins the translation to the exact 3.0 form.
///
/// The 3.0 side is a fixture of its own, with a committed output, so the newer
/// side needs none.
const PARITY_FIXTURES: &[Parity] = &[
    Parity {
        newer: "oas31_nullable",
        base: "nullable",
        mode: Mode::Models,
    },
    Parity {
        newer: "oas31_value_constraints",
        base: "value_constraints",
        mode: Mode::Models,
    },
    Parity {
        newer: "oas31_server_multipart_body",
        base: "server_multipart_body",
        mode: Mode::Server,
    },
    Parity {
        newer: "oas31_combined_inline_nullable",
        base: "combined_inline_nullable",
        mode: Mode::Combined,
    },
];

/// One pair of [`PARITY_FIXTURES`].
struct Parity {
    /// The fixture stem of the newer document.
    newer: &'static str,
    /// The fixture stem of the 3.0 document it translates to.
    base: &'static str,
    /// What both generate.
    mode: Mode,
}

/// The configuration a parity pair generates under, matching the one the 3.0
/// fixture's own test uses.
#[derive(Debug, Clone, Copy)]
enum Mode {
    Models,
    Server,
    Combined,
}

/// Server fixtures whose generated axum interface is compile-checked against a
/// committed file.
///
/// These exercise the server generator (a different axis from the schema
/// [`TEST_TABLE`]): path parameters, JSON request bodies, and typed responses.
/// Each must have a `#[test]` via [`server_generated_tests!`].
const SERVER_FIXTURES: &[&str] = &[
    "server_union_traits",
    "server_petstore",
    "server_refs",
    "server_query_params",
    "server_header_params",
    "server_default_range_responses",
    "server_cookie_params",
    "server_component_param_ref",
    "server_component_body_ref",
    "server_component_param_ref_pet",
    "server_xfile_refs",
    "multi_spec_compose",
    "server_response_headers",
    "server_text_body",
    "server_form_body",
    "server_multipart_body",
    "server_json_charset",
    "server_multi_content_request",
    "server_multi_content_response",
    "server_prune",
    "server_filtering",
    "server_urls",
    "server_auth",
];

/// Server fixtures whose generation must fail with a documented error, covering
/// the slice's deliberate limitations (for example an unrecognized HTTP status code).
const SERVER_UNSUPPORTED_FIXTURES: &[&str] = &[
    "server_unsupported_unknown_status",
    "server_unsupported_xfile_response_ref",
    "server_unsupported_object_path_param",
    "server_unsupported_path_param_not_in_template",
    "server_unsupported_undeclared_path_param",
    "server_unsupported_object_query_param",
    "server_unsupported_explode_false_query_param",
    "server_unsupported_array_header_param",
    "server_unsupported_object_cookie_param",
    "server_unsupported_bytes_cookie_param",
    "server_unsupported_xfile_param_ref",
    "server_unsupported_xfile_body_ref",
    "server_unsupported_missing_schema_ref",
    "server_unsupported_xfile_missing_component",
    "server_unsupported_xfile_missing_schema",
    "server_unsupported_xfile_name_clash",
    "server_unsupported_xfile_direction_split",
    "server_unsupported_xfile_no_import_mapping",
    "server_unsupported_xfile_object_path_param",
    "server_unsupported_object_response_header",
    "server_unsupported_bytes_response_header",
    "server_unsupported_colliding_response_headers",
    "server_unsupported_ref_response_header",
    "server_unsupported_reserved_response_header",
    "server_unsupported_only_binary_body",
    "server_unsupported_only_binary_response",
    "server_unsupported_multipart_response",
    "server_unsupported_text_non_string_body",
    "server_unsupported_form_scalar_body",
    "server_unsupported_form_ref_scalar_body",
    "server_unsupported_multipart_nonobject_body",
    "server_unsupported_multipart_object_field",
    "server_unsupported_multipart_xfile_field",
    "server_unsupported_multipart_xfile_body",
    "server_unsupported_multipart_combined",
];

/// Client fixtures whose generated blocking `reqwest` client is compile-checked
/// against a committed file. These exercise the client generator: path/query/
/// header/cookie inputs, single-content request bodies, typed responses, and
/// security schemes (bearer, basic, and API-key credentials).
const CLIENT_FIXTURES: &[&str] = &[
    "client_union_traits",
    "client_widgets",
    "client_auth",
    "client_multipart_request",
    "client_negotiated_request",
    "client_negotiated_response",
    "client_form_response",
];

/// Client fixtures whose generation must fail with a documented error, covering
/// the request/response shapes the client generator does not support yet.
const CLIENT_UNSUPPORTED_FIXTURES: &[&str] = &[
    "client_unsupported_oauth2",
    "client_unsupported_ref_scheme",
    "client_unsupported_undeclared_scheme",
];

/// Fixtures generated with both the server and client enabled, exercising the
/// flat crate-root layout in which the server and client share one file and the
/// same per-operation types alongside the component models.
const COMBINED_FIXTURES: &[&str] = &[
    "combined_inline_nullable",
    "combined_keyword_operations",
    "combined_read_write_only",
    "combined_prelude_value_names",
    "combined_server_client",
    "combined_response_name_collision",
    "combined_x_rust_derive",
];

/// Combined fixtures whose generation must fail because a component schema is
/// named like a crate-root interface type the flat layout emits (`Api`,
/// `Client`, `ClientError`). Each is rejected with a `TypeNameCollision`.
const COMBINED_UNSUPPORTED_FIXTURES: &[&str] = &[
    "combined_reserved_name_api",
    "combined_reserved_name_client",
    "combined_reserved_name_client_error",
    "combined_reserved_name_base64_bytes",
];

/// Fixtures for name collisions. The golden-file tests do not cover these,
/// because some must fail and others need a config option or an extension.
///
/// `type_name_collision_error` must fail. Two schema names collapse onto one Rust
/// identifier, and the spec offers no remedy. `type_name_collision_suffix` must
/// succeed, because `output-options.type-name-suffix` resolves the collision.
///
/// The `operation_name_collision_*` fixtures do the same for a method name.
/// `_error` and `_synthesised` must fail, `_rust_name` succeeds through
/// `x-rust-name`, and `_filtered` succeeds because a filter removes one of the two
/// operations before lowering. The tests below exercise each one.
///
/// `duplicate_type_name_hoisted` must fail. A hoisted inline type takes the name
/// of a component schema, which the component-name resolution pass cannot see.
/// The `operation_type_collision_*` fixtures cover two per-operation types that
/// take one name. Both need a `response-type-suffix` to reach the clash, so both
/// succeed with the default config and fail with that option set.
const NAMING_COLLISION_FIXTURES: &[&str] = &[
    "nullable_name_collision",
    "nullable_rename_collision",
    "type_name_collision_error",
    "type_name_collision_suffix",
    "type_name_collision_pruned",
    "type_name_collision_reachable",
    "type_name_collision_inline_overlap",
    "operation_name_collision_error",
    "operation_name_collision_rust_name",
    "operation_name_collision_synthesised",
    "operation_name_collision_filtered",
    "duplicate_type_name_hoisted",
    "operation_type_collision_one_operation",
    "operation_type_collision_two_operations",
    "operation_type_collision_aggregated",
    "operation_type_collision_reserved",
];

/// Absolute path to the crate's `tests` directory.
fn tests_dir() -> PathBuf {
    return Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
}

/// Distinct fixture stems referenced by rows with the given status.
fn fixtures_with(status: Status) -> BTreeSet<&'static str> {
    return TEST_TABLE
        .iter()
        .filter(|feature| {
            return feature.status == status;
        })
        .filter_map(|feature| {
            return feature.fixture;
        })
        .collect();
}

/// Regenerate `stem`'s output and assert it matches the committed file.
///
/// Refresh the committed files after an intentional change with
/// `make update-generated`
/// (`UPDATE_GENERATED=1 cargo test -p oapi-codegen --test coverage`).
fn assert_generated_matches(stem: &str) {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
    let generated_file = dir.join("generated").join(format!("{stem}.rs"));

    let generated = oapi_codegen::generate_models_string(&fixture).unwrap_or_else(|err| {
        panic!("generating `{stem}` failed: {err}");
    });

    if std::env::var_os("UPDATE_GENERATED").is_some() {
        std::fs::write(&generated_file, &generated).unwrap_or_else(|err| {
            panic!("writing `{stem}` failed: {err}");
        });
        return;
    }

    let expected = std::fs::read_to_string(&generated_file).unwrap_or_else(|err| {
        panic!("reading `{stem}` failed (run `make update-generated`): {err}");
    });
    assert_eq!(
        generated, expected,
        "generated output for `{stem}` drifted from tests/generated/{stem}.rs; \
         run `make update-generated` if this change is intentional",
    );
}

/// Emit one `#[test]` per supported fixture (so each shows in the test output)
/// plus a `GENERATED_TEST_STEMS` catalogue used to guard against drift. The stem
/// list must match the supported fixtures in [`TEST_TABLE`] — enforced by
/// [`generated_tests_cover_supported_fixtures`].
macro_rules! generated_tests {
    ($($stem:ident),+ $(,)?) => {
        $(
            #[test]
            fn $stem() {
                assert_generated_matches(stringify!($stem));
            }
        )+

        const GENERATED_TEST_STEMS: &[&str] = &[$(stringify!($stem)),+];
    };
}

generated_tests!(
    allof_merge,
    anyof_untagged,
    array_types,
    ext_vendor_extensions,
    ext_x_rust_derive,
    ext_x_rust_type,
    freeform_any,
    integer_formats,
    map_alias,
    metadata_docs,
    nullable,
    number_formats,
    object_additional_properties,
    object_deny_unknown_fields,
    prelude_result_name,
    prelude_value_names,
    schema_defaults,
    object_nested_inline,
    object_optional_required,
    oneof_discriminator,
    oneof_untagged,
    oneof_variant_naming,
    union_duplicate,
    union_semantics,
    union_prelude_names,
    compose_shared,
    primitive_scalars,
    recursive_schema,
    read_write_only,
    ref_local,
    integer_enum,
    string_enum,
    string_formats,
    value_constraints,
    type_name_collisions,
    oas31_schema_keywords,
);

/// The generated `#[test]`s must cover exactly the supported fixtures, so a new
/// supported fixture cannot be added without its own `#[test]`.
#[test]
fn generated_tests_cover_supported_fixtures() {
    let covered: BTreeSet<&str> = GENERATED_TEST_STEMS.iter().copied().collect();
    assert_eq!(
        covered,
        fixtures_with(Status::Supported),
        "the `generated_tests!` list is out of sync with the supported fixtures in TEST_TABLE",
    );
}

/// Configuration that enables the axum server generator.
fn server_config() -> oapi_codegen::Config {
    let mut import_mapping = std::collections::BTreeMap::new();
    import_mapping.insert("schemas/widgets.yaml".to_owned(), "crate::apimodel".to_owned());
    import_mapping.insert("schemas/shared.yaml".to_owned(), "crate::apimodel".to_owned());
    // The compose fixtures use no stand-in. `compose_shared.yaml` is generated
    // by the same generator, so the two runs must agree on every name.
    import_mapping.insert(
        "compose_shared.yaml".to_owned(),
        "crate::generated::compose_shared".to_owned(),
    );
    import_mapping.insert(
        "schemas/compose_clash.yaml".to_owned(),
        "crate::generated::compose_clash".to_owned(),
    );
    import_mapping.insert(
        "schemas/compose_marked.yaml".to_owned(),
        "crate::generated::compose_marked".to_owned(),
    );
    return oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            std_http_server: true,
            server_urls: true,
            ..Default::default()
        },
        import_mapping,
        ..Default::default()
    };
}

/// Regenerate `stem`'s server output and assert it matches the committed file.
///
/// Refresh the committed files after an intentional change with
/// `make update-generated`
/// (`UPDATE_GENERATED=1 cargo test -p oapi-codegen --test coverage`).
fn assert_server_generated_matches(stem: &str) {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
    let generated_file = dir.join("generated").join(format!("{stem}.rs"));

    let generated = oapi_codegen::generate(&fixture, &server_config()).unwrap_or_else(|err| {
        panic!("generating server `{stem}` failed: {err}");
    });

    if std::env::var_os("UPDATE_GENERATED").is_some() {
        std::fs::write(&generated_file, &generated).unwrap_or_else(|err| {
            panic!("writing `{stem}` failed: {err}");
        });
        return;
    }

    let expected = std::fs::read_to_string(&generated_file).unwrap_or_else(|err| {
        panic!("reading `{stem}` failed (run `make update-generated`): {err}");
    });
    assert_eq!(
        generated, expected,
        "generated server output for `{stem}` drifted from tests/generated/{stem}.rs; \
         run `make update-generated` if this change is intentional",
    );
}

/// Emit one `#[test]` per server fixture (so each shows in the test output) plus
/// a `SERVER_GENERATED_TEST_STEMS` catalogue used to guard against drift. The
/// stem list must match [`SERVER_FIXTURES`] — enforced by
/// [`server_generated_tests_cover_server_fixtures`].
macro_rules! server_generated_tests {
    ($($stem:ident),+ $(,)?) => {
        $(
            #[test]
            fn $stem() {
                assert_server_generated_matches(stringify!($stem));
            }
        )+

        const SERVER_GENERATED_TEST_STEMS: &[&str] = &[$(stringify!($stem)),+];
    };
}

server_generated_tests!(
    server_union_traits,
    server_petstore,
    server_refs,
    server_query_params,
    server_header_params,
    server_default_range_responses,
    server_cookie_params,
    server_component_param_ref,
    server_component_body_ref,
    server_component_param_ref_pet,
    server_xfile_refs,
    multi_spec_compose,
    server_response_headers,
    server_text_body,
    server_form_body,
    server_multipart_body,
    server_json_charset,
    server_multi_content_request,
    server_multi_content_response,
    server_prune,
    server_filtering,
    server_urls,
    server_auth,
);

/// The server `#[test]`s must cover exactly the supported server fixtures.
#[test]
fn server_generated_tests_cover_server_fixtures() {
    let covered: BTreeSet<&str> = SERVER_GENERATED_TEST_STEMS.iter().copied().collect();
    let expected: BTreeSet<&str> = SERVER_FIXTURES.iter().copied().collect();
    assert_eq!(
        covered, expected,
        "the `server_generated_tests!` list is out of sync with SERVER_FIXTURES",
    );
}

/// Unsupported server fixtures must be rejected with an error, never silently
/// mishandled — covering the slice's documented limitations.
#[test]
fn server_unsupported_features_are_rejected() {
    let dir = tests_dir();
    for stem in SERVER_UNSUPPORTED_FIXTURES {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        let result = oapi_codegen::generate(&fixture, &server_config());
        assert!(
            result.is_err(),
            "`{stem}` is catalogued as unsupported but server generation succeeded",
        );
    }
}

/// A property that sets both direction marks is rejected **for that**, and not
/// for whatever else the lowering pass trips over first.
///
/// `unsupported_features_are_rejected` asserts `is_err()` only, so it passes on
/// any error at all. The OpenAPI specification calls the combination invalid, so
/// the message must name both keywords and leave the author with one remedy.
#[test]
fn a_property_that_sets_both_direction_marks_names_both_in_the_message() {
    let fixture = tests_dir().join("fixtures").join("read_write_only_conflict.yaml");
    let error = oapi_codegen::generate_models_string(&fixture).expect_err("both marks must be rejected");
    let message = format!("{error}");
    assert!(
        message.contains("`readOnly` and `writeOnly` are both set"),
        "the message must name both keywords: {message}",
    );
}

/// A cross-file reference to a schema the direction pass splits is rejected, and
/// the message names the two shapes the other run emits.
///
/// The run that writes the operations resolves the reference by name alone, so
/// it cannot tell which shape the author meant. Emitting the plain name compiles
/// nothing, because the models crate declares neither.
///
/// The target carries an `x-rust-name`, so the message must name the shapes that
/// the chosen name builds, not the shapes that the schema name builds.
#[test]
fn a_cross_file_reference_to_a_split_schema_is_rejected() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("server_unsupported_xfile_direction_split.yaml");
    let error = oapi_codegen::generate(&fixture, &server_config()).expect_err("a split target must be rejected");
    let message = format!("{error}");
    assert!(
        message.contains("ShipmentRequest") && message.contains("ShipmentResponse"),
        "the message must name both shapes: {message}",
    );
    assert!(
        !message.contains("ParcelRequest") && !message.contains("ParcelResponse"),
        "the message must not name a shape the models run never emits: {message}",
    );
}

/// Unused component schemas are pruned by default, but retained when
/// `output-options.skip-prune` is set — mirroring `oapi-codegen`'s pruning.
#[test]
fn skip_prune_retains_unused_schemas() {
    let fixture = tests_dir().join("fixtures").join("server_prune.yaml");

    let pruned = oapi_codegen::generate(&fixture, &server_config()).expect("generating pruned server output failed");
    assert!(
        pruned.contains("struct Thing") && pruned.contains("struct Child"),
        "schemas reachable from an operation must survive pruning",
    );
    assert!(
        !pruned.contains("Unreferenced") && !pruned.contains("OnlyViaUnreferenced"),
        "schemas no operation references must be pruned by default",
    );

    let mut config = server_config();
    config.output_options.skip_prune = true;
    let unpruned = oapi_codegen::generate(&fixture, &config).expect("generating unpruned server output failed");
    assert!(
        unpruned.contains("struct Unreferenced") && unpruned.contains("struct OnlyViaUnreferenced"),
        "skip-prune must retain schemas no operation references",
    );
}

/// Path to the shared filtering fixture (three tagged/untagged operations).
fn filtering_fixture() -> PathBuf {
    return tests_dir().join("fixtures").join("server_filtering.yaml");
}

/// `exclude-tags` drops operations carrying an excluded tag, and pruning then
/// removes any component schema the dropped operation uniquely referenced.
#[test]
fn filter_exclude_tags_drops_tagged_operations() {
    let mut config = server_config();
    config.output_options.exclude_tags = vec!["admin".to_owned()];

    let generated =
        oapi_codegen::generate(&filtering_fixture(), &config).expect("generating filtered server output failed");
    assert!(
        generated.contains("fn list_pets") && generated.contains("fn health_check"),
        "operations without the excluded tag must be kept",
    );
    assert!(
        !generated.contains("fn get_stats"),
        "operations carrying an excluded tag must be dropped",
    );
    assert!(
        generated.contains("struct Pet") && !generated.contains("struct Stats"),
        "a schema referenced only by a dropped operation must be pruned",
    );
}

/// `include-tags` keeps only operations carrying one of the included tags;
/// untagged operations are dropped.
#[test]
fn filter_include_tags_keeps_only_tagged_operations() {
    let mut config = server_config();
    config.output_options.include_tags = vec!["pets".to_owned()];

    let generated =
        oapi_codegen::generate(&filtering_fixture(), &config).expect("generating filtered server output failed");
    assert!(
        generated.contains("fn list_pets"),
        "operations with an included tag must be kept",
    );
    assert!(
        !generated.contains("fn get_stats") && !generated.contains("fn health_check"),
        "operations without an included tag (including untagged) must be dropped",
    );
}

/// `exclude-operation-ids` drops operations by `operationId`; the rest survive.
#[test]
fn filter_exclude_operation_ids_drops_named_operations() {
    let mut config = server_config();
    config.output_options.exclude_operation_ids = vec!["healthCheck".to_owned()];

    let generated =
        oapi_codegen::generate(&filtering_fixture(), &config).expect("generating filtered server output failed");
    assert!(
        generated.contains("fn list_pets") && generated.contains("fn get_stats"),
        "operations not named in exclude-operation-ids must be kept",
    );
    assert!(
        !generated.contains("fn health_check"),
        "operations named in exclude-operation-ids must be dropped",
    );
}

/// `include-operation-ids` keeps only operations whose `operationId` is listed.
#[test]
fn filter_include_operation_ids_keeps_only_named_operations() {
    let mut config = server_config();
    config.output_options.include_operation_ids = vec!["listPets".to_owned()];

    let generated =
        oapi_codegen::generate(&filtering_fixture(), &config).expect("generating filtered server output failed");
    assert!(
        generated.contains("fn list_pets"),
        "operations named in include-operation-ids must be kept",
    );
    assert!(
        !generated.contains("fn get_stats") && !generated.contains("fn health_check"),
        "operations not named in include-operation-ids must be dropped",
    );
}

/// `exclude-schemas` removes named component schemas from models generation,
/// leaving the rest intact. Models-only generation never prunes, so a negative
/// control (generation without the option) proves the removal is attributable to
/// `exclude-schemas` and not to pruning.
#[test]
fn filter_exclude_schemas_removes_named_models() {
    let models_only = oapi_codegen::config::Generate {
        models: true,
        ..Default::default()
    };

    let baseline = oapi_codegen::Config {
        generate: models_only.clone(),
        ..Default::default()
    };
    let unfiltered =
        oapi_codegen::generate(&filtering_fixture(), &baseline).expect("generating baseline models failed");
    assert!(
        unfiltered.contains("struct Standalone"),
        "without exclude-schemas the schema must be generated (models-only never prunes)",
    );

    let config = oapi_codegen::Config {
        generate: models_only,
        output_options: oapi_codegen::config::OutputOptions {
            exclude_schemas: vec!["Standalone".to_owned()],
            ..Default::default()
        },
        ..Default::default()
    };
    let generated = oapi_codegen::generate(&filtering_fixture(), &config).expect("generating filtered models failed");
    assert!(
        generated.contains("struct Pet") && generated.contains("struct Stats"),
        "schemas not named in exclude-schemas must be generated",
    );
    assert!(
        !generated.contains("struct Standalone"),
        "schemas named in exclude-schemas must not be generated",
    );
}

/// Path to the shared server-URLs fixture (three servers: a const, a builder
/// with an enum variable, and an `x-rust-name` server).
fn server_urls_fixture() -> PathBuf {
    return tests_dir().join("fixtures").join("server_urls.yaml");
}

/// `server-urls` is opt-in: without the flag no server constants or builders are
/// emitted, even when the spec declares `servers:`.
#[test]
fn server_urls_are_not_emitted_without_the_flag() {
    let config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            std_http_server: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let generated = oapi_codegen::generate(&server_urls_fixture(), &config).expect("generating server output failed");
    assert!(
        !generated.contains("SERVER_URL_PRODUCTION") && !generated.contains("fn server_url_regional"),
        "server URLs must not be emitted unless `generate.server-urls` is set",
    );
}

/// `server-urls` is independent of the models/server/client artifacts: it is
/// emitted for a models-only configuration too.
#[test]
fn server_urls_emit_in_models_only_mode() {
    let config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            models: true,
            server_urls: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let generated = oapi_codegen::generate(&server_urls_fixture(), &config).expect("generating models output failed");
    assert!(
        generated.contains("pub const SERVER_URL_PRODUCTION: &str = \"https://api.example.com/v1\";"),
        "the variable-free server must emit a string constant",
    );
    assert!(
        generated.contains("pub fn server_url_regional(") && generated.contains("port: ServerUrlRegionalPort"),
        "a server with an enum variable must emit a builder taking the enum type",
    );
    assert!(
        generated.contains("pub fn sandbox("),
        "`x-rust-name` overrides the derived server identifier",
    );
}

/// `embedded-spec` is not implemented; the library `generate()` must reject it
/// rather than silently ignore the flag (as the CLI already does).
#[test]
fn embedded_spec_is_rejected() {
    let config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            models: true,
            embedded_spec: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let result = oapi_codegen::generate(&server_urls_fixture(), &config);
    assert!(
        matches!(result, Err(oapi_codegen::Error::Unimplemented(mode)) if mode == "embedded-spec"),
        "generate() must reject the unimplemented `embedded-spec` flag",
    );
}

/// Configuration that enables the blocking `reqwest` client generator.
fn client_config() -> oapi_codegen::Config {
    return oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            client: true,
            ..Default::default()
        },
        ..Default::default()
    };
}

/// Regenerate `stem`'s client output and assert it matches the committed file.
///
/// Refresh the committed files after an intentional change with
/// `make update-generated`
/// (`UPDATE_GENERATED=1 cargo test -p oapi-codegen --test coverage`).
fn assert_client_generated_matches(stem: &str) {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
    let generated_file = dir.join("generated").join(format!("{stem}.rs"));

    let generated = oapi_codegen::generate(&fixture, &client_config()).unwrap_or_else(|err| {
        panic!("generating client `{stem}` failed: {err}");
    });

    if std::env::var_os("UPDATE_GENERATED").is_some() {
        std::fs::write(&generated_file, &generated).unwrap_or_else(|err| {
            panic!("writing `{stem}` failed: {err}");
        });
        return;
    }

    let expected = std::fs::read_to_string(&generated_file).unwrap_or_else(|err| {
        panic!("reading `{stem}` failed (run `make update-generated`): {err}");
    });
    assert_eq!(
        generated, expected,
        "generated client output for `{stem}` drifted from tests/generated/{stem}.rs; \
         run `make update-generated` if this change is intentional",
    );
}

/// Emit one `#[test]` per client fixture (so each shows in the test output) plus
/// a `CLIENT_GENERATED_TEST_STEMS` catalogue used to guard against drift. The
/// stem list must match [`CLIENT_FIXTURES`] — enforced by
/// [`client_generated_tests_cover_client_fixtures`].
macro_rules! client_generated_tests {
    ($($stem:ident),+ $(,)?) => {
        $(
            #[test]
            fn $stem() {
                assert_client_generated_matches(stringify!($stem));
            }
        )+

        const CLIENT_GENERATED_TEST_STEMS: &[&str] = &[$(stringify!($stem)),+];
    };
}

client_generated_tests!(
    client_union_traits,
    client_widgets,
    client_auth,
    client_multipart_request,
    client_negotiated_request,
    client_negotiated_response,
    client_form_response,
);

/// The client `#[test]`s must cover exactly the supported client fixtures.
#[test]
fn client_generated_tests_cover_client_fixtures() {
    let covered: BTreeSet<&str> = CLIENT_GENERATED_TEST_STEMS.iter().copied().collect();
    let expected: BTreeSet<&str> = CLIENT_FIXTURES.iter().copied().collect();
    assert_eq!(
        covered, expected,
        "the `client_generated_tests!` list is out of sync with CLIENT_FIXTURES",
    );
}

/// Unsupported client fixtures must be rejected with an error, never silently
/// mishandled — covering the request/response shapes the client cannot emit yet.
#[test]
fn client_unsupported_features_are_rejected() {
    let dir = tests_dir();
    for stem in CLIENT_UNSUPPORTED_FIXTURES {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        let result = oapi_codegen::generate(&fixture, &client_config());
        assert!(
            result.is_err(),
            "`{stem}` is catalogued as unsupported but client generation succeeded",
        );
    }
}

/// Configuration that enables both the axum server and the `reqwest` client, so
/// they are emitted together flat at the crate root.
fn combined_config() -> oapi_codegen::Config {
    return oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            std_http_server: true,
            client: true,
            ..Default::default()
        },
        ..Default::default()
    };
}

/// The combined configuration for `stem`. `combined_response_name_collision`
/// carries a schema named `GetWidgetResponse` that clashes with the generated
/// response enum, so it sets `response-type-suffix` to `Resp` to move the enum
/// aside (`GetWidgetResp`); every other fixture uses the default suffix.
fn combined_config_for(stem: &str) -> oapi_codegen::Config {
    let mut config = combined_config();
    if stem == "combined_response_name_collision" {
        config.output_options.response_type_suffix = Some("Resp".to_owned());
    }
    return config;
}

/// Regenerate `stem`'s combined server+client output and assert it matches the
/// committed file.
///
/// Refresh the committed files after an intentional change with
/// `make update-generated`
/// (`UPDATE_GENERATED=1 cargo test -p oapi-codegen --test coverage`).
fn assert_combined_generated_matches(stem: &str) {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
    let generated_file = dir.join("generated").join(format!("{stem}.rs"));

    let generated = oapi_codegen::generate(&fixture, &combined_config_for(stem)).unwrap_or_else(|err| {
        panic!("generating combined `{stem}` failed: {err}");
    });

    if std::env::var_os("UPDATE_GENERATED").is_some() {
        std::fs::write(&generated_file, &generated).unwrap_or_else(|err| {
            panic!("writing `{stem}` failed: {err}");
        });
        return;
    }

    let expected = std::fs::read_to_string(&generated_file).unwrap_or_else(|err| {
        panic!("reading `{stem}` failed (run `make update-generated`): {err}");
    });
    assert_eq!(
        generated, expected,
        "generated combined output for `{stem}` drifted from tests/generated/{stem}.rs; \
         run `make update-generated` if this change is intentional",
    );
}

/// Emit one `#[test]` per combined fixture (so each shows in the test output)
/// plus a `COMBINED_GENERATED_TEST_STEMS` catalogue used to guard against drift.
/// The stem list must match [`COMBINED_FIXTURES`] — enforced by
/// [`combined_generated_tests_cover_combined_fixtures`].
macro_rules! combined_generated_tests {
    ($($stem:ident),+ $(,)?) => {
        $(
            #[test]
            fn $stem() {
                assert_combined_generated_matches(stringify!($stem));
            }
        )+

        const COMBINED_GENERATED_TEST_STEMS: &[&str] = &[$(stringify!($stem)),+];
    };
}

combined_generated_tests!(
    combined_inline_nullable,
    combined_keyword_operations,
    combined_read_write_only,
    combined_prelude_value_names,
    combined_server_client,
    combined_response_name_collision,
    combined_x_rust_derive,
);

/// The prefix a package golden's root file and companion directory carry, which
/// keeps them apart from the flat golden of the same fixture.
const PACKAGE_PREFIX: &str = "package_";

/// Regenerate `stem`'s combined output as a package and assert every file
/// matches its committed counterpart.
///
/// The flat goldens cover what the emitter produces. These cover how it splits
/// that across files: the module declarations, the imports each file needs, and
/// the visibility a name has to carry to reach the module that uses it. Only
/// `tests/generated.rs`, which mounts the root file, can prove the tree compiles.
///
/// The comparison goes through the same [`oapi_codegen::check_package`] a
/// consumer's `--check` runs, so a leftover file from an earlier shape of the
/// output fails here too.
///
/// Refresh the committed files after an intentional change with
/// `make update-generated`
/// (`UPDATE_GENERATED=1 cargo test -p oapi-codegen --test coverage`).
fn assert_package_generated_matches(stem: &str) {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
    let root = dir.join("generated").join(format!("{PACKAGE_PREFIX}{stem}.rs"));

    let package = oapi_codegen::generate_package(&fixture, &combined_config_for(stem), &root).unwrap_or_else(|err| {
        panic!("generating package `{stem}` failed: {err}");
    });

    if std::env::var_os("UPDATE_GENERATED").is_some() {
        oapi_codegen::write_package(&root, &package).unwrap_or_else(|err| {
            panic!("writing package `{stem}` failed: {err}");
        });
        return;
    }

    let drift = oapi_codegen::check_package(&root, &package).unwrap_or_else(|err| {
        panic!("comparing package `{stem}` failed (run `make update-generated`): {err}");
    });
    assert_eq!(
        drift,
        oapi_codegen::PackageDrift::None,
        "generated package for `{stem}` drifted from tests/generated/{PACKAGE_PREFIX}{stem}/; \
         run `make update-generated` if this change is intentional",
    );
}

/// Emit one `#[test]` per combined fixture for the package layout.
///
/// The tests live in their own module, so each keeps the fixture's name without
/// colliding with the flat test of the same name.
macro_rules! package_generated_tests {
    ($($stem:ident),+ $(,)?) => {
        mod package_layout {
            $(
                #[test]
                fn $stem() {
                    super::assert_package_generated_matches(stringify!($stem));
                }
            )+
        }
    };
}

package_generated_tests!(
    combined_inline_nullable,
    nullable,
    combined_keyword_operations,
    combined_prelude_value_names,
    combined_server_client,
    combined_response_name_collision,
    combined_x_rust_derive,
);

/// Without `response-type-suffix`, a schema named like an operation's response
/// enum must fail generation rather than silently rename either item. The hint
/// leads with the surgical `x-rust-name` remedy before the broad suffix option.
#[test]
fn response_name_collision_without_suffix_fails() {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join("combined_response_name_collision.yaml");
    let err = oapi_codegen::generate(&fixture, &combined_config())
        .expect_err("expected a type-name collision without response-type-suffix");
    let oapi_codegen::Error::TypeNameCollision { hint, .. } = &err else {
        panic!("expected TypeNameCollision, got: {err:?}");
    };
    let x_rust_name = hint.find("x-rust-name").expect("hint should mention x-rust-name");
    let suffix = hint
        .find("response-type-suffix")
        .expect("hint should mention response-type-suffix");
    assert!(
        x_rust_name < suffix,
        "hint should lead with the surgical `x-rust-name` remedy before `response-type-suffix`, got: {hint}",
    );
}

/// Two distinct schema names that collapse onto one Rust identifier must stop
/// generation. The generator once renamed the second schema to `OrderItem2`. That
/// silent rename picked a public type name on the author's behalf, which the
/// fail-fast design forbids.
#[test]
fn schema_name_collision_without_remedy_fails() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_error.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("colliding schema names must stop generation");
    let message = err.to_string();
    assert!(
        !message.contains("OrderItem2"),
        "the generator must not invent a numeric name, got: {message}",
    );
    assert!(
        message.contains("OrderItem") && message.contains("order-item") && message.contains("orderItem"),
        "the error must name the identifier and both schemas, got: {message}",
    );

    // The remedy lives in the `hint` field, which the console prints under the
    // message. Asserting on the field keeps `Display` free of the hint, so the
    // CLI does not print the same text twice.
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    let first = problems.first().expect("at least one problem");
    let oapi_codegen::Error::SchemaNameCollision { hint, ident, .. } = first else {
        panic!("expected SchemaNameCollision, got: {first:?}");
    };
    assert_eq!(ident, "OrderItem");
    assert!(
        hint.contains("x-rust-name") && hint.contains("type-name-suffix"),
        "the hint must name both remedies, got: {hint}",
    );
    assert!(
        hint.contains("OrderItemAlt"),
        "the hint example must use the Rust identifier, got: {hint}",
    );
    assert!(
        !message.contains("x-rust-name"),
        "`Display` must not repeat the hint that the console prints, got: {message}",
    );
}

/// A hoisted inline type that takes the name of a component schema must stop
/// generation. The component-name resolution pass compares `components` entries
/// only, so it sees one `FooBar` and reports nothing. The emitted item names hold
/// the duplicate, which is why the check reads the final module.
#[test]
fn hoisted_inline_type_that_duplicates_a_schema_fails() {
    let fixture = tests_dir().join("fixtures").join("duplicate_type_name_hoisted.yaml");
    let err = oapi_codegen::generate_models_string(&fixture)
        .expect_err("a hoisted inline type that duplicates a schema name must stop generation");
    let oapi_codegen::Error::DuplicateTypeName { name, hint } = &err else {
        panic!("expected DuplicateTypeName, got: {err:?}");
    };
    assert_eq!(name, "FooBar");
    // An inline schema carries no name to override, so advice to rename "the
    // schema" with `x-rust-name` would be impossible to follow. The hint must
    // name an action the author can take.
    assert!(
        hint.contains("enclosing component schema") && hint.contains("$ref"),
        "the hint must offer a remedy that an inline schema allows, got: {hint}",
    );
    assert!(
        !err.to_string().contains("x-rust-name"),
        "`Display` must not repeat the hint that the console prints, got: {err}",
    );
}

/// The same duplicate must also stop a server run, which reaches the check
/// through a different path than models-only generation.
#[test]
fn hoisted_inline_duplicate_fails_for_the_server() {
    let fixture = tests_dir().join("fixtures").join("duplicate_type_name_hoisted.yaml");
    let err = oapi_codegen::generate(&fixture, &server_config())
        .expect_err("a hoisted duplicate must stop a server run as well");
    assert!(
        matches!(&err, oapi_codegen::Error::DuplicateTypeName { name, .. } if name == "FooBar"),
        "expected DuplicateTypeName for `FooBar`, got: {err:?}",
    );
}

/// Two per-operation types of one operation that take one name must fail. No
/// method name can separate two types of one operation, so the hint must name the
/// suffix that made them equal and must not suggest `x-rust-name`.
#[test]
fn operation_types_of_one_operation_that_collide_fail() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_one_operation.yaml");
    let mut config = server_config();
    config.output_options.response_type_suffix = Some("Query".to_owned());
    let err = oapi_codegen::generate(&fixture, &config)
        .expect_err("a response enum that takes its own query-struct name must stop generation");
    let oapi_codegen::Error::OperationTypeCollision { name, hint, .. } = &err else {
        panic!("expected OperationTypeCollision, got: {err:?}");
    };
    assert_eq!(name, "AQuery");
    assert!(
        hint.contains("response-type-suffix") && !hint.contains("x-rust-name"),
        "the hint must name the suffix and must not suggest a method rename, got: {hint}",
    );
    let message = err.to_string();
    assert!(
        message.contains("response enum") && message.contains("query-parameter struct"),
        "the message must name both artifacts, got: {message}",
    );
}

/// The same spec must generate with the default suffix. The clash comes from the
/// configured suffix and not from the spec, so the check must not reject a spec
/// that no option breaks.
#[test]
fn operation_types_of_one_operation_generate_by_default() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_one_operation.yaml");
    oapi_codegen::generate(&fixture, &server_config())
        .expect("the default response suffix must leave this spec free of collisions");
}

/// Two per-operation types of two different operations that take one name must
/// fail. A method name can separate them here, so the hint names `x-rust-name` on
/// one of the two operations.
#[test]
fn operation_types_of_two_operations_that_collide_fail() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_two_operations.yaml");
    let mut config = server_config();
    config.output_options.response_type_suffix = Some("AltQuery".to_owned());
    let err = oapi_codegen::generate(&fixture, &config)
        .expect_err("per-operation types of two operations that take one name must fail");
    let oapi_codegen::Error::OperationTypeCollision {
        name,
        first,
        second,
        hint,
    } = &err
    else {
        panic!("expected OperationTypeCollision, got: {err:?}");
    };
    assert_eq!(name, "AAltQuery");
    assert!(
        first.contains("`a`") && second.contains("`a_alt`"),
        "the problem must name both operations, got: {first} / {second}",
    );
    assert!(
        hint.contains("x-rust-name") && hint.contains("a_alt"),
        "the hint must offer a method rename on a named operation, got: {hint}",
    );
}

/// One run must report every per-operation collision. Two operations that each
/// clash cost one run, not one run for each clash.
#[test]
fn operation_type_collisions_are_reported_together() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_aggregated.yaml");
    let mut config = server_config();
    // This suffix makes the response enum of each operation take the name of that
    // operation's own query-parameter struct, so both operations clash.
    config.output_options.response_type_suffix = Some("Query".to_owned());
    let err = oapi_codegen::generate(&fixture, &config).expect_err("both collisions must fail generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    assert_eq!(
        problems.len(),
        2,
        "one run must report every collision, got: {problems:?}"
    );
    let report = problems
        .iter()
        .map(|problem| {
            return problem.to_string();
        })
        .collect::<Vec<String>>()
        .join("\n");
    assert!(
        report.contains("AQuery") && report.contains("BQuery"),
        "the report must cover both operations, got: {report}",
    );
}

/// A per-operation type that takes the name of a generator interface must stop
/// generation. The reserved names were once compared against component models
/// only, so a response enum named `Api` emitted both `pub enum Api` and
/// `pub trait Api` and exited successfully.
#[test]
fn operation_type_that_takes_a_reserved_name_fails() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_reserved.yaml");
    // A suffix with no identifier characters leaves each response enum named after
    // its operation alone, so `api` produces the reserved name `Api`.
    let mut config = server_config();
    config.output_options.response_type_suffix = Some("-".to_owned());
    let err = oapi_codegen::generate(&fixture, &config)
        .expect_err("a response enum named like the `Api` trait must stop generation");
    let oapi_codegen::Error::OperationTypeCollision { name, first, hint, .. } = &err else {
        panic!("expected OperationTypeCollision, got: {err:?}");
    };
    assert_eq!(name, "Api");
    assert!(
        first.contains("server interface trait"),
        "the problem must name the interface that reserves the name, got: {first}",
    );
    // The interface name is fixed, so the remedy must act on the operation.
    assert!(
        hint.contains("x-rust-name") && hint.contains("api"),
        "the hint must offer a method rename on the operation, got: {hint}",
    );
}

/// The client target reserves `Client` and `ClientError`. Both must be checked
/// against per-operation types, and one run must report both.
#[test]
fn operation_types_that_take_client_reserved_names_fail() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_reserved.yaml");
    let mut config = client_config();
    config.output_options.response_type_suffix = Some("-".to_owned());
    let err = oapi_codegen::generate(&fixture, &config).expect_err("both reserved client names must collide");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    let report = problems
        .iter()
        .map(|problem| {
            return problem.to_string();
        })
        .collect::<Vec<String>>()
        .join("\n");
    assert!(
        report.contains("`Client`") && report.contains("`ClientError`"),
        "one run must report both reserved names, got: {report}",
    );
}

/// A model that takes the name of a prelude type the file writes without a path
/// must stop generation. Such a model emits one item and duplicates nothing, so
/// no other collision check sees it. It shadows the prelude instead, and the
/// generated file stops compiling.
#[test]
fn a_model_that_shadows_a_prelude_type_fails() {
    let fixture = tests_dir().join("fixtures").join("unsupported_prelude_shadowing.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("a model named `Option` must stop generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    // One run reports every shadowed name, so the author fixes them together.
    assert_eq!(problems.len(), 4, "expected every shadowed name, got: {problems:?}");
    let report = err.to_string();
    for name in ["Option", "String", "Vec", "Box"] {
        assert!(report.contains(name), "the report must name `{name}`, got: {report}");
    }
}

/// A `$ref` to a schema the document does not declare must stop generation.
///
/// The generator once read the name out of the pointer and asked no question,
/// so `$ref: "#/components/schemas/Missing"` at a property wrote
/// `pub x: Option<Missing>` and reported success. Nothing declares `Missing`,
/// so the file does not compile. A silent bad output is worse than an error.
#[test]
fn a_ref_to_a_missing_schema_fails() {
    let fixture = tests_dir().join("fixtures").join("unsupported_missing_schema_ref.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("a ref with no target must stop generation");
    let report = err.to_string();
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    // The fixture holds an absent target at a property, at an alias, and at a
    // map value. One run reports all three, so the author fixes them together.
    assert!(
        problems
            .iter()
            .all(|problem| return matches!(*problem, oapi_codegen::Error::UnresolvedRef(_))),
        "an absent target is an unresolved ref, got: {problems:?}"
    );
    for name in ["AbsentProperty", "AbsentAlias", "AbsentValue"] {
        assert!(
            report.contains(name),
            "the report must name the absent target `{name}`, got: {report}"
        );
    }
}

/// The remedy must name a rename, because the prelude name is fixed.
#[test]
fn the_prelude_shadowing_hint_offers_a_rename() {
    let fixture = tests_dir().join("fixtures").join("unsupported_prelude_shadowing.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("a shadowing model must stop generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    let first = problems.first().expect("at least one problem");
    let oapi_codegen::Error::PreludeShadowing { hint, used_for, .. } = first else {
        panic!("expected PreludeShadowing, got: {first:?}");
    };
    assert!(
        hint.contains("x-rust-name"),
        "the hint must offer a rename, got: {hint}"
    );
    assert!(!used_for.is_empty(), "the problem must say what needs the name");
}

/// A prelude name is only held when the run writes it. Models name no `Result`,
/// so a model of that name generates. A server writes `Result` in every method
/// signature, so the same document fails there.
#[test]
fn prelude_name_check_is_target_scoped() {
    let fixture = tests_dir().join("fixtures").join("prelude_result_name.yaml");
    oapi_codegen::generate_models_string(&fixture).expect("models alone name no `Result`");
    let err = oapi_codegen::generate(&fixture, &server_config()).expect_err("a server writes `Result` in every method");
    assert!(
        matches!(err, oapi_codegen::Error::PreludeShadowing { .. }),
        "expected PreludeShadowing, got: {err:?}",
    );
}

/// A value name is not a type name. `Ok`, `Err`, `Some`, and `None` name values,
/// and a *braced* `struct` takes a type name only, so those four must generate.
/// The generated file under `tests/generated` compiles as proof.
///
/// This covers models-only output. `combined_prelude_value_names` covers the
/// harder case, where a server and a client write `Ok(..)`, `Err(..)`, `Some(..)`,
/// and `None` around models of those names. Both rest on
/// `every_generated_struct_is_braced`.
#[test]
fn a_model_named_after_a_prelude_value_generates() {
    let fixture = tests_dir().join("fixtures").join("prelude_value_names.yaml");
    let code = oapi_codegen::generate_models_string(&fixture).expect("a prelude value name is free");
    assert!(
        code.contains("pub struct Ok") && code.contains("pub struct None"),
        "the models must keep their names, got: {code}",
    );
    // The same file still writes `Option` for an optional field, which proves the
    // four names left it alone.
    assert!(
        code.contains("pub maybe: Option<String>"),
        "the file must still name the prelude `Option`, got: {code}",
    );
}

/// A reserved name is only reserved when its target is requested. The server-only
/// `Api` trait must not block an operation whose response enum takes that name in a
/// client-only run.
#[test]
fn reserved_name_check_for_operation_types_is_target_scoped() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_type_collision_reserved.yaml");
    let mut config = client_config();
    config.output_options.response_type_suffix = Some("Response".to_owned());
    oapi_codegen::generate(&fixture, &config).expect("a client-only run must not reserve the server-only `Api` name");
}

/// One run must report every independent collision. A spec with two separate
/// collisions costs one run, not one run for each collision.
#[test]
fn independent_collisions_are_reported_together() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_error.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("colliding schema names must fail");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    // Three names collapse onto `OrderItem`, giving two collisions, and
    // `price-tag`/`priceTag` give a third.
    assert_eq!(problems.len(), 3, "expected every collision, got: {problems:?}");
    let message = err.to_string();
    assert!(
        message.contains("OrderItem") && message.contains("PriceTag"),
        "the report must cover both collision groups, got: {message}",
    );
}

/// `output-options.type-name-suffix` resolves a collision without an annotation
/// on each schema. The third colliding name takes the suffix twice, because the
/// once-suffixed name is already taken.
#[test]
fn type_name_suffix_resolves_collisions() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_suffix.yaml");
    let mut config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            models: true,
            ..Default::default()
        },
        ..Default::default()
    };
    config.output_options.type_name_suffix = Some("Alt".to_owned());
    let code = oapi_codegen::generate(&fixture, &config).expect("a configured suffix must resolve the collision");
    for expected in [
        "pub struct OrderItem",
        "pub struct OrderItemAlt",
        "pub struct OrderItemAltAlt",
    ] {
        assert!(code.contains(expected), "missing `{expected}` in:\n{code}");
    }
    assert!(
        code.contains("pub item: Option<OrderItemAlt>"),
        "a reference must resolve to the suffixed name, got:\n{code}",
    );
}

/// A `type-name-suffix` that adds no characters to a Rust type name is an error.
///
/// Casing drops punctuation and separators, so `Foo` plus `-` gives `Foo` again.
/// Such a suffix cannot resolve a collision. The generator once searched for a
/// free name that it could never produce, and that search did not end.
///
/// The error is explicit, and the generator does not treat the suffix as unset. A
/// silent fallback would report a collision and tell the author to set
/// `type-name-suffix`, which the author already did.
#[test]
fn type_name_suffix_without_identifier_characters_fails() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_suffix.yaml");
    for suffix in ["", " ", "-", "_", "...", "-_-"] {
        let mut config = oapi_codegen::Config {
            generate: oapi_codegen::config::Generate {
                models: true,
                ..Default::default()
            },
            ..Default::default()
        };
        config.output_options.type_name_suffix = Some(suffix.to_owned());
        let err =
            oapi_codegen::generate(&fixture, &config).expect_err("a suffix that adds no characters must be rejected");
        assert!(
            matches!(&err, oapi_codegen::Error::InvalidTypeNameSuffix { .. }),
            "expected an InvalidTypeNameSuffix for `{suffix}`, got: {err:?}",
        );
    }
}

/// A suffix that carries punctuation is fine when it also carries an identifier
/// character. `-v2` reduces to `V2`, which does lengthen the name.
#[test]
fn type_name_suffix_with_punctuation_and_letters_is_accepted() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_suffix.yaml");
    let mut config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            models: true,
            ..Default::default()
        },
        ..Default::default()
    };
    config.output_options.type_name_suffix = Some("-v2".to_owned());
    let code = oapi_codegen::generate(&fixture, &config).expect("`-v2` resolves the collisions");
    assert!(code.contains("pub struct OrderItem "), "plain name is kept: {code}");
    assert!(code.contains("pub struct OrderItemV2 "), "suffix applied once: {code}");
    assert!(
        code.contains("pub struct OrderItemV2v2 "),
        "suffix repeated for the third collision: {code}",
    );
}

/// A server configuration for a collision fixture, with pruning under control of
/// the caller. The four tests below differ only in this flag and the fixture.
fn prune_config(skip_prune: bool) -> oapi_codegen::Config {
    let mut config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            std_http_server: true,
            ..Default::default()
        },
        ..Default::default()
    };
    config.output_options.skip_prune = skip_prune;
    return config;
}

/// Pruning drops a schema that no operation reaches, so a collision between two
/// dropped schemas causes no problem in the output and must not stop generation.
///
/// The generator once resolved every type name before it knew which models the
/// file holds, so two unused schemas failed a run that emitted neither of them.
#[test]
fn collision_between_pruned_schemas_is_not_an_error() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_pruned.yaml");
    let code = oapi_codegen::generate(&fixture, &prune_config(false))
        .expect("a collision between two pruned schemas must not stop generation");
    assert!(
        code.contains("pub struct Widget"),
        "the reachable model is kept: {code}"
    );
    assert!(
        !code.contains("OrderItem") && !code.contains("PriceTag"),
        "neither colliding schema is emitted: {code}",
    );
}

/// `skip-prune` keeps every schema, so each collision reaches the output and one
/// run must report all of them.
#[test]
fn collision_between_unused_schemas_fails_with_skip_prune() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_pruned.yaml");
    let err = oapi_codegen::generate(&fixture, &prune_config(true))
        .expect_err("`skip-prune` emits every schema, so the collisions must stop generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    assert_eq!(problems.len(), 2, "expected both collisions, got: {problems:?}");
}

/// Pruning keys reachability on the canonical `PascalCase` name, so a reference to
/// one schema of a collision keeps both. Both then reach the output, and
/// generation must stop.
#[test]
fn collision_that_survives_pruning_fails() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_reachable.yaml");
    let err = oapi_codegen::generate(&fixture, &prune_config(false))
        .expect_err("a collision the operation reaches must stop generation");
    let oapi_codegen::Error::SchemaNameCollision { ident, .. } = &err else {
        panic!("expected a single SchemaNameCollision, got: {err:?}");
    };
    assert_eq!(ident, "OrderItem");
}

/// A hoisted inline type can take the same name as two colliding component
/// schemas that no operation reaches. Generation must still stop.
///
/// Pruning is name-based, so the hoisted item keeps the two unused components as
/// well. Three items then share one name, and `rustc` rejects that with `E0428`.
/// The name is what does not compile, whatever schema each item came from, so the
/// check must stay keyed on the emitted identifier. Narrowing it to the component
/// schemas that reachability alone keeps would emit code that does not build.
#[test]
fn collision_that_a_hoisted_inline_name_keeps_alive_fails() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("type_name_collision_inline_overlap.yaml");
    let err = oapi_codegen::generate(&fixture, &prune_config(false))
        .expect_err("three items sharing one name must stop generation");
    let oapi_codegen::Error::SchemaNameCollision { ident, .. } = &err else {
        panic!("expected a single SchemaNameCollision, got: {err:?}");
    };
    assert_eq!(ident, "FooBar");
}

/// The test above must not make every unused collision an error again. A collision
/// on a name that no emitted item takes still generates, which is the point of the
/// post-prune check.
#[test]
fn unused_collision_on_a_free_name_still_generates() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_pruned.yaml");
    let code = oapi_codegen::generate(&fixture, &prune_config(false))
        .expect("an unused collision on an otherwise free name must not stop generation");
    assert!(
        !code.contains("OrderItem"),
        "the unused colliding schemas are not emitted: {code}",
    );
}

/// A `server-urls`-only run emits constants and no type, so it resolves no type
/// name. Neither a collision nor an unusable `type-name-suffix` concerns it.
///
/// This matches `response-type-suffix`, which only a server or client run reads.
/// An option is checked by the run that uses it, and a spec-wide pass over the
/// schemas would otherwise fail a run that emits none of them.
#[test]
fn server_urls_only_ignores_type_name_options() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_error.yaml");
    let mut config = oapi_codegen::Config {
        generate: oapi_codegen::config::Generate {
            server_urls: true,
            ..Default::default()
        },
        ..Default::default()
    };
    // Both a collision in the spec and a suffix that cannot resolve one. Neither
    // reaches the output, so neither stops the run.
    config.output_options.type_name_suffix = Some("-".to_owned());
    let code = oapi_codegen::generate(&fixture, &config).expect("a server-urls-only run emits no type to collide");
    assert!(
        !code.contains("OrderItem"),
        "a server-urls-only run emits no model: {code}",
    );
}

/// Models-only generation prunes nothing, so every collision reaches the file
/// even when no operation refers to it.
#[test]
fn collision_between_unused_schemas_fails_for_models_only() {
    let fixture = tests_dir().join("fixtures").join("type_name_collision_pruned.yaml");
    let err = oapi_codegen::generate_models_string(&fixture)
        .expect_err("models-only generation emits every schema, so the collisions must stop generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    assert_eq!(problems.len(), 2, "expected both collisions, got: {problems:?}");
}

/// Two `operationId`s that collapse onto one Rust method name must stop
/// generation, and one run must report every collision.
///
/// Every artifact of an operation derives from its method name, so a collision
/// emitted a duplicate trait method, response enum, and handler, and pointed both
/// routes at one handler. `rustc` rejects that with `E0428`.
#[test]
fn colliding_operation_ids_fail() {
    let fixture = tests_dir().join("fixtures").join("operation_name_collision_error.yaml");
    let err = oapi_codegen::generate(&fixture, &server_config())
        .expect_err("two operations that produce one method name must stop generation");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    assert_eq!(problems.len(), 2, "expected both collisions, got: {problems:?}");
    let report = problems
        .iter()
        .map(|problem| {
            return problem.to_string();
        })
        .collect::<Vec<String>>()
        .join("\n");
    assert!(
        report.contains("list_widgets") && report.contains("get_thing"),
        "the report names both colliding method names, got: {report}",
    );
    assert!(
        report.contains("get /widgets") && report.contains("get /gadgets"),
        "the report names the route of each colliding operation, got: {report}",
    );
}

/// The client emitter derives its names from the same lowered operation, so it
/// must reject the same collision. One check in the shared lowering pass covers
/// both emitters.
#[test]
fn colliding_operation_ids_fail_for_the_client() {
    let fixture = tests_dir().join("fixtures").join("operation_name_collision_error.yaml");
    let err = oapi_codegen::generate(&fixture, &client_config())
        .expect_err("a client run derives the same names, so the collision must stop it");
    let oapi_codegen::Error::Validation { problems } = &err else {
        panic!("expected an aggregated Validation error, got: {err:?}");
    };
    assert_eq!(problems.len(), 2, "expected both collisions, got: {problems:?}");
}

/// `x-rust-name` is the only escape hatch for an operation, and it names every
/// artifact of that operation and not the trait method alone.
#[test]
fn x_rust_name_resolves_an_operation_collision() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_name_collision_rust_name.yaml");
    let code = oapi_codegen::generate(&fixture, &server_config())
        .expect("`x-rust-name` must resolve the collision it exists for");
    for expected in [
        "fn list_widgets",
        "fn list_gadgets",
        "enum ListWidgetsResponse",
        "enum ListGadgetsResponse",
        "list_gadgets_handler",
    ] {
        assert!(
            code.contains(expected),
            "the override names every artifact, and `{expected}` is missing from: {code}",
        );
    }
}

/// An operation with no `operationId` takes its name from the method and the path,
/// so two such paths can collide as well. The remedy differs, because there is no
/// `operationId` to change.
#[test]
fn colliding_synthesised_operation_names_fail() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_name_collision_synthesised.yaml");
    let err = oapi_codegen::generate(&fixture, &server_config())
        .expect_err("two synthesised names that collide must stop generation");
    let oapi_codegen::Error::OperationNameCollision { ident, hint, .. } = &err else {
        panic!("expected a single OperationNameCollision, got: {err:?}");
    };
    assert_eq!(ident, "get_widgets_list");
    assert!(
        hint.contains("declares no `operationId`"),
        "the remedy must address the missing `operationId`, got: {hint}",
    );
}

/// Filtering runs before lowering, so a collision that a filter removes must not
/// stop generation. This is the trap the schema-name check fell into: reporting a
/// collision between an item the file holds and one that it never emits.
#[test]
fn operation_collision_a_filter_removes_still_generates() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("operation_name_collision_filtered.yaml");
    let mut config = server_config();
    config
        .output_options
        .exclude_operation_ids
        .push("listWidgets".to_owned());
    let code = oapi_codegen::generate(&fixture, &config)
        .expect("only one operation survives the filter, so no collision remains");
    assert!(
        code.contains("fn list_widgets"),
        "the operation that survives is emitted: {code}",
    );
    assert!(
        !code.contains("/gadgets"),
        "the operation the filter removes is not emitted: {code}",
    );
}

/// A parameter declared `in: path` with no matching `{placeholder}` in the path
/// template must fail generation with a guided error rather than silently drop
/// the parameter from the generated signature.
#[test]
fn path_param_not_in_template_is_rejected() {
    let dir = tests_dir();
    let fixture = dir
        .join("fixtures")
        .join("server_unsupported_path_param_not_in_template.yaml");
    let err = oapi_codegen::generate(&fixture, &server_config())
        .expect_err("a path parameter missing from the template must be rejected");
    assert!(
        matches!(&err, oapi_codegen::Error::InvalidPathParameter { name, .. } if name == "tz"),
        "expected InvalidPathParameter for `tz`, got: {err:?}",
    );
    let message = err.to_string();
    assert!(
        message.contains("`tz`") && message.contains("{tz}"),
        "error should name the parameter and the missing placeholder, got: {message}",
    );
}

/// A `{placeholder}` in the path template with no declared `in: path` parameter
/// must fail generation with a guided error rather than silently assume the
/// parameter is a `String`, matching Go `oapi-codegen`'s bidirectional strictness.
#[test]
fn undeclared_path_placeholder_is_rejected() {
    let dir = tests_dir();
    let fixture = dir
        .join("fixtures")
        .join("server_unsupported_undeclared_path_param.yaml");
    let err = oapi_codegen::generate(&fixture, &server_config())
        .expect_err("a path placeholder with no declared parameter must be rejected");
    assert!(
        matches!(&err, oapi_codegen::Error::UndeclaredPathParameter { name, .. } if name == "id"),
        "expected UndeclaredPathParameter for `id`, got: {err:?}",
    );
    let message = err.to_string();
    assert!(
        message.contains("{id}") && message.contains("in: path"),
        "error should name the placeholder and the missing declaration, got: {message}",
    );
}

/// An empty `response-type-suffix` is treated as unset: it must fall back to
/// the default suffix rather than emit suffix-less response enums, so the
/// collision fixture fails exactly as it does without any suffix.
#[test]
fn empty_response_suffix_falls_back_to_default() {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join("combined_response_name_collision.yaml");
    let mut config = combined_config();
    config.output_options.response_type_suffix = Some(String::new());
    let err = oapi_codegen::generate(&fixture, &config)
        .expect_err("an empty response-type-suffix must fall back to the default and still collide");
    assert!(
        matches!(err, oapi_codegen::Error::TypeNameCollision { .. }),
        "expected TypeNameCollision, got: {err:?}",
    );
}

/// The dependency report must reflect real generated output: a combined
/// server+client references at least serde/http/axum/reqwest, and every crate it
/// names is one the generator can actually emit. This ties `required_dependencies`
/// to emitted code (not just synthetic strings), so a new crate the emitters
/// start referencing — which will also force a new dev-dependency to compile the
/// goldens — is a prompt to extend the report.
#[test]
fn dependency_report_reflects_generated_output() {
    let fixture = tests_dir().join("fixtures").join("combined_server_client.yaml");
    let code = oapi_codegen::generate(&fixture, &combined_config()).expect("combined generation failed");
    let names: Vec<&str> = oapi_codegen::deps::required_dependencies(&code)
        .iter()
        .map(|dep| return dep.name)
        .collect();

    for expected in ["serde", "http", "axum", "reqwest"] {
        assert!(
            names.contains(&expected),
            "report is missing `{expected}`; got {names:?}"
        );
    }

    const KNOWN: &[&str] = &[
        "serde",
        "serde_json",
        "jiff",
        "uuid",
        "base64",
        "http",
        "axum",
        "axum-extra",
        "reqwest",
        "percent-encoding",
        "serde_urlencoded",
    ];
    for name in &names {
        assert!(KNOWN.contains(name), "report named an unexpected crate `{name}`");
    }

    for stem in ["oneof_untagged", "anyof_untagged", "union_semantics"] {
        let fixture = tests_dir().join("fixtures").join(format!("{stem}.yaml"));
        let code = oapi_codegen::generate_models_string(&fixture).expect("union generation");
        let dependencies = oapi_codegen::deps::required_dependencies(&code);
        assert!(
            dependencies
                .iter()
                .any(|dependency| return dependency.name == "serde_json"),
            "{stem}"
        );
        assert!(
            dependencies.iter().all(|dependency| return dependency.name != "regex"),
            "{stem}"
        );
    }
}

#[test]
fn anyof_accessor_collisions_name_the_conflicting_method() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("unsupported_union_accessor_collision.yaml");
    let error = oapi_codegen::generate_models_string(&fixture).expect_err("accessor collision");
    let message = error.to_string();
    assert!(message.contains("as_value"), "{message}");
    assert!(message.contains("x-rust-name"), "{message}");
}

/// with the same name at the crate root.
#[test]
fn reserved_interface_name_collision_fails() {
    let dir = tests_dir();
    let cases = [
        ("combined_reserved_name_api", "Api", "server interface trait"),
        ("combined_reserved_name_client", "Client", "client struct"),
        (
            "combined_reserved_name_client_error",
            "ClientError",
            "client error enum",
        ),
        (
            "combined_reserved_name_base64_bytes",
            "Base64Bytes",
            "`format: byte` type",
        ),
    ];
    for (stem, schema_name, artifact) in cases {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        let err = oapi_codegen::generate(&fixture, &combined_config())
            .expect_err(&format!("expected a collision for schema named `{schema_name}`"));
        match err {
            oapi_codegen::Error::TypeNameCollision {
                name, artifact: got, ..
            } => {
                assert_eq!(name, schema_name);
                assert_eq!(got, artifact);
            }
            other => panic!("expected TypeNameCollision for `{schema_name}`, got: {other:?}"),
        }
    }
}

/// The models-only library call emits the same helper types, so it rejects a
/// schema named like one, rather than writing the name twice.
#[test]
fn models_only_generation_rejects_a_reserved_helper_name() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("combined_reserved_name_base64_bytes.yaml");
    let err = oapi_codegen::generate_models_string(&fixture).expect_err("expected a collision for `Base64Bytes`");
    match err {
        oapi_codegen::Error::TypeNameCollision { name, artifact, .. } => {
            assert_eq!(name, "Base64Bytes");
            assert_eq!(artifact, "`format: byte` type");
        }
        other => panic!("expected TypeNameCollision for `Base64Bytes`, got: {other:?}"),
    }
}

/// A reserved name is only reserved when its target is requested: the
/// server-only `Api` trait must not block a schema named `Api` in a
/// client-only generation.
#[test]
fn reserved_interface_name_is_target_scoped() {
    let fixture = tests_dir().join("fixtures").join("combined_reserved_name_api.yaml");
    oapi_codegen::generate(&fixture, &client_config())
        .expect("a schema named `Api` must not collide when only the client is generated");
}

#[test]
fn nullable_helper_name_is_reserved_only_when_emitted() {
    for fixture in ["nullable_name_collision", "nullable_rename_collision"] {
        let path = tests_dir().join("fixtures").join(format!("{fixture}.yaml"));
        let mut config = oapi_codegen::Config::default();
        config.generate.models = true;
        assert!(matches!(
            oapi_codegen::generate(&path, &config),
            Err(oapi_codegen::Error::TypeNameCollision { name, .. }) if name == "Nullable"
        ));
        config.output_options.exclude_schemas = vec!["Text".to_owned()];
        let source = oapi_codegen::generate(&path, &config).expect("unused helper name is available");
        assert!(source.contains("pub type Nullable = String;"));
        assert!(!source.contains("pub enum Nullable"));
    }
    let path = tests_dir().join("fixtures/combined_inline_nullable.yaml");
    let mut config = combined_config();
    config.output_options.skip_prune = true;
    assert!(matches!(
        oapi_codegen::generate(&path, &config),
        Err(oapi_codegen::Error::TypeNameCollision { name, .. }) if name == "Nullable"
    ));
    assert!(matches!(
        oapi_codegen::generate_package(&path, &config, std::path::Path::new("unused.rs")),
        Err(oapi_codegen::Error::TypeNameCollision { name, .. }) if name == "Nullable"
    ));
}

/// Whether `generated` declares `name` as a `trait`, `struct`, or `enum` item.
/// The match requires an item keyword before the name and a non-identifier
/// character after it, so a longer identifier that merely shares the prefix
/// (e.g. `ClientError` when looking for `Client`) does not count.
fn declares_type(generated: &str, name: &str) -> bool {
    return ["trait", "struct", "enum"].iter().any(|keyword| {
        let needle = format!("{keyword} {name}");
        return generated.match_indices(&needle).any(|(index, matched)| {
            let after = generated[index + matched.len()..].chars().next();
            return after.is_none_or(|next| return !next.is_alphanumeric() && next != '_');
        });
    });
}

/// Every reserved interface name must actually be declared in the combined
/// output, so renaming an emitted interface without updating its reserved-name
/// constant (which will let a real collision slip through) breaks this test.
#[test]
fn reserved_names_are_declared_in_combined_output() {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join("nullable.yaml");
    let mut generated =
        oapi_codegen::generate(&fixture, &combined_config()).expect("generating combined server+client output failed");
    assert!(generated.contains("DirectionalValueRequest"));
    assert!(generated.contains("DirectionalValueResponse"));
    assert!(!generated.contains("struct Account"));
    let dates = dir.join("fixtures").join("combined_server_client.yaml");
    generated.push_str(&oapi_codegen::generate(&dates, &combined_config()).expect("generating dated output failed"));
    let targets = oapi_codegen::emit::Targets {
        server: true,
        client: true,
    };
    for reserved in oapi_codegen::emit::reserved_type_names(targets) {
        assert!(
            declares_type(&generated, reserved.name),
            "reserved name `{}` ({}) is not declared in the combined output",
            reserved.name,
            reserved.description,
        );
    }
}

/// The combined `#[test]`s must cover exactly the combined fixtures.
#[test]
fn combined_generated_tests_cover_combined_fixtures() {
    let covered: BTreeSet<&str> = COMBINED_GENERATED_TEST_STEMS.iter().copied().collect();
    let expected: BTreeSet<&str> = COMBINED_FIXTURES.iter().copied().collect();
    assert_eq!(
        covered, expected,
        "the `combined_generated_tests!` list is out of sync with COMBINED_FIXTURES",
    );
}

/// Every supported generated file must be a module of `tests/generated.rs` so its
/// emitted code is type-checked against real serde/jiff/uuid.
///
/// `#[path]` and not `include!`, because a generated file opens with an inner
/// attribute and `include!` cannot carry one.
#[test]
fn generated_outputs_are_compile_checked() {
    let source = include_str!("generated.rs");
    let stems = fixtures_with(Status::Supported)
        .into_iter()
        .chain(SERVER_FIXTURES.iter().copied())
        .chain(CLIENT_FIXTURES.iter().copied())
        .chain(COMBINED_FIXTURES.iter().copied());
    for stem in stems {
        let needle = format!("#[path = \"{stem}.rs\"]");
        assert!(
            source.contains(&needle),
            "tests/generated.rs does not compile-check `{stem}`; \
             add a `{needle} pub mod {stem};`",
        );
    }
}

/// Unsupported fixtures must be rejected with an error, never silently mishandled.
#[test]
fn unsupported_features_are_rejected() {
    let dir = tests_dir();
    for stem in fixtures_with(Status::Unsupported) {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        let result = oapi_codegen::generate_models_string(&fixture);
        assert!(
            result.is_err(),
            "`{stem}` is catalogued as unsupported but generation succeeded",
        );
    }
}

/// A document that declares an unsupported version is rejected **for its
/// version**, and not for whatever else the parser trips over first.
///
/// `unsupported_features_are_rejected` asserts `is_err()` only, so it passes on
/// any error at all. That is too weak here. A newer document holding a construct
/// 3.0 lacks fails the typed 3.0 parse with `invalid type: sequence, expected a
/// string`, which names no version and gives the author no remedy. The version
/// gate therefore reads `openapi:` from the untyped tree, before the translation
/// and the parse, and this test pins the ordering. Both fixtures must report the
/// same variant: one would parse as 3.0, and one would not.
#[test]
fn an_unsupported_version_is_rejected_for_its_version_and_not_by_the_parser() {
    let dir = tests_dir();
    for stem in ["unsupported_spec_version", "unsupported_spec_version_newer_syntax"] {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        // No `return` on this arm: `panic!` diverges, so `implicit_return` does
        // not apply and `diverging_sub_expression` rejects the `return`.
        let error = oapi_codegen::generate_models_string(&fixture).err().unwrap_or_else(|| {
            panic!("`{stem}` declares an unsupported version and generation succeeded");
        });
        assert!(
            matches!(error, oapi_codegen::Error::UnsupportedSpecVersion { .. }),
            "`{stem}` must be rejected as UnsupportedSpecVersion, and reported as: {error}",
        );
    }
}

/// A newer document and the 3.0 document it translates to generate the same
/// code, byte for byte.
///
/// The translation claims each construct it rewrites means what its 3.0 form
/// means. Equal output under the configuration the 3.0 fixture is tested with
/// is the check that the claim holds, down to the field order and the
/// documentation.
#[test]
fn a_newer_document_generates_what_its_3_0_form_generates() {
    let dir = tests_dir();
    for parity in PARITY_FIXTURES {
        let generate = |stem: &str| {
            let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
            let generated = match parity.mode {
                Mode::Models => oapi_codegen::generate_models_string(&fixture),
                Mode::Server => oapi_codegen::generate(&fixture, &server_config()),
                Mode::Combined => oapi_codegen::generate(&fixture, &combined_config_for(stem)),
            };
            return generated.unwrap_or_else(|err| panic!("generating `{stem}` failed: {err}"));
        };
        assert_eq!(
            generate(parity.newer),
            generate(parity.base),
            "`{}` must generate what `{}` generates under {:?}",
            parity.newer,
            parity.base,
            parity.mode,
        );
    }
}

/// Each parity pair is a newer document and a 3.0 one, so a pair cannot compare
/// a document with itself or with another document of its own version.
#[test]
fn parity_pairs_compare_a_newer_document_with_a_3_0_one() {
    let dir = tests_dir();
    let version = |stem: &str| {
        let text = std::fs::read_to_string(dir.join("fixtures").join(format!("{stem}.yaml")))
            .unwrap_or_else(|err| panic!("reading `{stem}` failed: {err}"));
        let value: serde_yaml::Value = serde_yaml::from_str(&text).expect("parse fixture");
        return value["openapi"].as_str().expect("an `openapi:` string").to_owned();
    };
    for parity in PARITY_FIXTURES {
        assert!(
            version(parity.base).starts_with("3.0."),
            "`{}` must be 3.0",
            parity.base
        );
        assert!(
            !version(parity.newer).starts_with("3.0."),
            "`{}` must be newer than 3.0",
            parity.newer
        );
    }
}

/// A 3.1 construct with no 3.0 form is rejected **as such**, with a pointer to
/// where the document writes it, and not by the parser or a later pass.
///
/// `unsupported_features_are_rejected` asserts `is_err()` only, which is too
/// weak: a construct the translation misses fails the typed parse with a message
/// about a YAML shape, or generates something that is not what the document
/// means.
#[test]
fn a_3_1_construct_without_a_3_0_form_is_rejected_where_it_is_written() {
    let dir = tests_dir();
    for (stem, at) in [
        (
            "oas31_unsupported_multiple_types",
            "/components/schemas/Widget/properties/id/type",
        ),
        (
            "oas31_unsupported_null_only",
            "/components/schemas/Widget/properties/nothing/type",
        ),
        (
            "oas31_unsupported_nullable_keyword",
            "/components/schemas/Widget/properties/name/nullable",
        ),
        (
            "oas31_unsupported_boolean_exclusive_bound",
            "/components/schemas/Widget/properties/ratio/exclusiveMinimum",
        ),
        (
            "oas31_unsupported_false_schema",
            "/components/schemas/Widget/properties/never",
        ),
        ("oas31_unsupported_const_and_enum", "/components/schemas/Widget/const"),
        (
            "oas31_unsupported_prefix_items",
            "/components/schemas/Point/prefixItems",
        ),
        ("oas31_unsupported_schema_dialect", "/jsonSchemaDialect"),
        ("oas31_unsupported_mutual_tls", "/components/securitySchemes/tls/type"),
    ] {
        let fixture = dir.join("fixtures").join(format!("{stem}.yaml"));
        // No `return` on this arm: `panic!` diverges, so `implicit_return` does
        // not apply and `diverging_sub_expression` rejects the `return`.
        let error = oapi_codegen::generate_models_string(&fixture).err().unwrap_or_else(|| {
            panic!("`{stem}` holds a 3.1 construct with no 3.0 form and generation succeeded");
        });
        assert!(
            matches!(&error, oapi_codegen::Error::UnsupportedConstruct { path, .. } if path == at),
            "`{stem}` must be rejected as UnsupportedConstruct at `{at}`, and reported as: {error}",
        );
    }
}

/// A 3.1 key in a 3.0 document names the version that defines it, because the
/// remedy is the `openapi:` value and not a different spelling.
#[test]
fn a_newer_key_in_an_older_document_names_its_version() {
    let fixture = tests_dir()
        .join("fixtures")
        .join("unsupported_31_key_in_30_document.yaml");
    let error = oapi_codegen::generate_models_string(&fixture)
        .err()
        .unwrap_or_else(|| panic!("a 3.0 document that writes `const` generated"));
    assert!(
        error.to_string().contains("`const` is an OpenAPI 3.1 key") && error.to_string().contains("openapi: 3.1.x"),
        "the error must name the version that defines `const`, and reads: {error}",
    );
}

/// A cycle of aliases is rejected **as a cycle**, and not as some other problem
/// the walk trips over first.
///
/// `unsupported_features_are_rejected` asserts `is_err()` only, which is too
/// weak here: the author needs to be told that two `$ref`s point at each other,
/// because nothing else in the document looks wrong.
#[test]
fn an_alias_cycle_is_rejected_as_a_cycle() {
    let dir = tests_dir();
    let fixture = dir.join("fixtures").join("unsupported_recursive_alias.yaml");
    // No `return` on this arm: `panic!` diverges, so `implicit_return` does not
    // apply and `diverging_sub_expression` rejects the `return`.
    let error = oapi_codegen::generate_models_string(&fixture).err().unwrap_or_else(|| {
        panic!("`unsupported_recursive_alias` holds a cycle of aliases and generation succeeded");
    });
    assert!(
        matches!(error, oapi_codegen::Error::RecursiveAlias { .. }),
        "the fixture must be rejected as RecursiveAlias, and reported as: {error}",
    );
}

/// Every fixture on disk must be catalogued, and every catalogued fixture must
/// exist — so nothing is tested without a recorded status and nothing is
/// recorded without being tested.
#[test]
fn fixtures_and_test_table_agree() {
    let dir = tests_dir();
    let fixtures = dir.join("fixtures");

    let referenced: BTreeSet<&str> = TEST_TABLE
        .iter()
        .filter_map(|feature| {
            return feature.fixture;
        })
        .chain(SERVER_FIXTURES.iter().copied())
        .chain(SERVER_UNSUPPORTED_FIXTURES.iter().copied())
        .chain(CLIENT_FIXTURES.iter().copied())
        .chain(CLIENT_UNSUPPORTED_FIXTURES.iter().copied())
        .chain(COMBINED_FIXTURES.iter().copied())
        .chain(COMBINED_UNSUPPORTED_FIXTURES.iter().copied())
        .chain(NAMING_COLLISION_FIXTURES.iter().copied())
        .chain(PARITY_FIXTURES.iter().map(|parity| return parity.newer))
        .collect();

    for stem in &referenced {
        let path = fixtures.join(format!("{stem}.yaml"));
        assert!(path.exists(), "TEST_TABLE references missing fixture `{stem}.yaml`");
    }

    let entries = std::fs::read_dir(&fixtures).expect("read fixtures dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        let is_yaml = path.extension().is_some_and(|ext| {
            return ext == "yaml";
        });
        if !is_yaml {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| {
                return s.to_str();
            })
            .expect("fixture stem");
        assert!(
            referenced.contains(stem),
            "fixture `{stem}.yaml` is not catalogued in TEST_TABLE",
        );
    }
}

/// Every generated `struct` must be braced, never a tuple or a unit `struct`.
///
/// This is what keeps `Ok`, `Err`, `Some`, and `None` free as schema names. A
/// braced `struct` takes a type name only. A tuple or unit `struct` takes the
/// value name of that identifier too, so a model named `Ok` would then shadow the
/// prelude variant, and every `Ok(..)` the generators write would stop compiling.
///
/// The invariant is implicit in the emitter, which writes `pub struct #name {..}`
/// at every site. This test states it, so a newtype added later fails here rather
/// than in a consumer's build.
#[test]
fn every_generated_struct_is_braced() {
    let dir = tests_dir().join("generated");
    let entries = std::fs::read_dir(&dir).expect("read generated dir");
    let mut checked = 0_usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if !path.extension().is_some_and(|ext| {
            return ext == "rs";
        }) {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("read generated file");
        for line in source.lines() {
            let Some(rest) = line.trim_start().strip_prefix("pub struct ") else {
                continue;
            };
            checked += 1;
            // A braced struct opens its body, or its generics, before anything
            // else. A tuple struct opens `(` and a unit struct ends at `;`.
            let tail = rest.trim_end();
            assert!(
                tail.ends_with('{') || tail.ends_with("{}"),
                "`{}` in {} is not a braced struct, which would take a prelude value name",
                tail,
                path.display(),
            );
        }
    }
    assert!(checked > 0, "no generated struct was checked, so the scan is broken");
}

/// The test table itself must be well-formed: unique elements, and every
/// supported/unsupported row backed by a fixture.
#[test]
fn test_table_is_well_formed() {
    let mut seen = BTreeSet::new();
    for feature in TEST_TABLE {
        assert!(
            seen.insert(feature.element),
            "duplicate TEST_TABLE element `{}`",
            feature.element,
        );
        match feature.status {
            Status::Supported | Status::Unsupported => {
                assert!(
                    feature.fixture.is_some(),
                    "element `{}` is {:?} but has no fixture",
                    feature.element,
                    feature.status,
                );
            }
            Status::Ignored | Status::Planned => {}
        }
    }
}

/// Asserts that every `openapiv3` schema enum variant is mapped to a catalogued
/// test-table element. Combined with the wildcard-free matches in [`anchor`], this
/// makes it impossible for a new upstream variant to slip through uncatalogued:
/// the match stops compiling, and this test fails if its element is missing.
#[test]
fn every_schema_variant_is_catalogued() {
    let elements: BTreeSet<&str> = TEST_TABLE
        .iter()
        .map(|feature| {
            return feature.element;
        })
        .collect();

    for element in anchor::all_elements() {
        assert!(
            elements.contains(element),
            "openapiv3 variant maps to `{element}`, which is missing from TEST_TABLE",
        );
    }
}

/// Wildcard-free matches over every `openapiv3` schema enum.
///
/// These exist purely to pin the set of OpenAPI constructs we know about: if a
/// future `openapiv3` release adds an enum variant, the corresponding match
/// becomes non-exhaustive and the crate fails to compile until the variant is
/// handled and added to [`TEST_TABLE`].
mod anchor {
    use openapiv3::AdditionalProperties;
    use openapiv3::AnySchema;
    use openapiv3::ArrayType;
    use openapiv3::BooleanType;
    use openapiv3::IntegerFormat;
    use openapiv3::IntegerType;
    use openapiv3::NumberFormat;
    use openapiv3::NumberType;
    use openapiv3::ObjectType;
    use openapiv3::ReferenceOr;
    use openapiv3::SchemaKind;
    use openapiv3::StringFormat;
    use openapiv3::StringType;
    use openapiv3::Type;

    /// Test-table element for a [`SchemaKind`] variant.
    fn schema_kind_element(kind: &SchemaKind) -> &'static str {
        match kind {
            SchemaKind::Type(ty) => {
                return type_element(ty);
            }
            SchemaKind::OneOf { .. } => {
                return "schema.oneOf";
            }
            SchemaKind::AllOf { .. } => {
                return "schema.allOf";
            }
            SchemaKind::AnyOf { .. } => {
                return "schema.anyOf";
            }
            SchemaKind::Not { .. } => {
                return "schema.not";
            }
            SchemaKind::Any(_) => {
                return "schema.any";
            }
        }
    }

    /// Test-table element for a [`Type`] variant.
    fn type_element(ty: &Type) -> &'static str {
        match ty {
            Type::String(_) => {
                return "schema.type.string";
            }
            Type::Number(_) => {
                return "schema.type.number";
            }
            Type::Integer(_) => {
                return "schema.type.integer";
            }
            Type::Object(_) => {
                return "schema.type.object";
            }
            Type::Array(_) => {
                return "schema.type.array";
            }
            Type::Boolean(_) => {
                return "schema.type.boolean";
            }
        }
    }

    /// Test-table element for a [`StringFormat`] variant.
    fn string_format_element(format: &StringFormat) -> &'static str {
        match format {
            StringFormat::Date => {
                return "format.string.date";
            }
            StringFormat::DateTime => {
                return "format.string.date-time";
            }
            StringFormat::Password => {
                return "format.string.password";
            }
            StringFormat::Byte => {
                return "format.string.byte";
            }
            StringFormat::Binary => {
                return "format.string.binary";
            }
        }
    }

    /// Test-table element for an [`IntegerFormat`] variant.
    fn integer_format_element(format: &IntegerFormat) -> &'static str {
        match format {
            IntegerFormat::Int32 => {
                return "format.integer.int32";
            }
            IntegerFormat::Int64 => {
                return "format.integer.int64";
            }
        }
    }

    /// Test-table element for a [`NumberFormat`] variant.
    fn number_format_element(format: &NumberFormat) -> &'static str {
        match format {
            NumberFormat::Float => {
                return "format.number.float";
            }
            NumberFormat::Double => {
                return "format.number.double";
            }
        }
    }

    /// Test-table element for an [`AdditionalProperties`] variant.
    fn additional_properties_element(value: &AdditionalProperties) -> &'static str {
        match value {
            AdditionalProperties::Any(true) => {
                return "object.additionalProperties.true";
            }
            AdditionalProperties::Any(false) => {
                return "object.additionalProperties.false";
            }
            AdditionalProperties::Schema(_) => {
                return "object.additionalProperties.schema";
            }
        }
    }

    /// Collect the test-table element for every variant of every catalogued enum, by
    /// constructing one value per variant. This both exercises the wildcard-free
    /// matches and feeds the catalogue cross-check, so a new upstream enum
    /// variant cannot pass without a corresponding [`super::TEST_TABLE`] row.
    pub fn all_elements() -> Vec<&'static str> {
        let dummy_ref = || {
            return ReferenceOr::Reference {
                reference: String::new(),
            };
        };
        let kinds = [
            SchemaKind::Type(Type::String(StringType::default())),
            SchemaKind::Type(Type::Number(NumberType::default())),
            SchemaKind::Type(Type::Integer(IntegerType::default())),
            SchemaKind::Type(Type::Object(ObjectType::default())),
            SchemaKind::Type(Type::Array(ArrayType {
                items: None,
                min_items: None,
                max_items: None,
                unique_items: false,
            })),
            SchemaKind::Type(Type::Boolean(BooleanType::default())),
            SchemaKind::OneOf { one_of: Vec::new() },
            SchemaKind::AllOf { all_of: Vec::new() },
            SchemaKind::AnyOf { any_of: Vec::new() },
            SchemaKind::Not {
                not: Box::new(dummy_ref()),
            },
            SchemaKind::Any(AnySchema::default()),
        ];
        let string_formats = [
            StringFormat::Date,
            StringFormat::DateTime,
            StringFormat::Password,
            StringFormat::Byte,
            StringFormat::Binary,
        ];
        let integer_formats = [IntegerFormat::Int32, IntegerFormat::Int64];
        let number_formats = [NumberFormat::Float, NumberFormat::Double];
        let additional = [
            AdditionalProperties::Any(true),
            AdditionalProperties::Any(false),
            AdditionalProperties::Schema(Box::new(dummy_ref())),
        ];

        let mut elements = Vec::new();
        for kind in &kinds {
            elements.push(schema_kind_element(kind));
        }
        for format in &string_formats {
            elements.push(string_format_element(format));
        }
        for format in &integer_formats {
            elements.push(integer_format_element(format));
        }
        for format in &number_formats {
            elements.push(number_format_element(format));
        }
        for value in &additional {
            elements.push(additional_properties_element(value));
        }
        return elements;
    }
}
