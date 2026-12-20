# Design decisions compared with Go

Rust and Go differ. This project keeps behavior similar to
[`oapi-codegen`](https://github.com/oapi-codegen/oapi-codegen), but some design
choices are different.

## Server: native async trait, axum only

- **Go:** Many framework targets from one plain interface.
- **Rust:** One `trait Api` with native async fn in traits, for axum 0.8.
- **Reason:** Stable Rust supports async traits directly. One framework keeps
  output clear and avoids extra macro dependencies.

There is one structured server mode. There is no unstructured handler mode.

## Typed status-code response enums

- **Go:** Per-status structs or context returns.
- **Rust:** One `enum <Op>Response` per operation, with one variant per status.

The same enum is the server response (`IntoResponse`) and the client success
type. New status codes require explicit match updates.

## Token-based generation, not templates

- **Go:** `text/template`, user override support.
- **Rust:** Build `TokenStream` with `quote!`, parse with `syn::File`, and
  format with `prettyplease`.

## Blocking `reqwest` client

The client returns `Result<<Op>Response, ClientError>`.
The default mode is blocking. It does not force an async runtime.

## Derive HTTP status semantics

Status codes come from `StatusCode` types in `http`, `axum`, and `reqwest`.
The project does not keep a separate manual status table.

## Direction-aware serde derives

Generated models derive only the serde traits they need.
Server-only response models derive `Serialize`.
Server-only request models derive `Deserialize`.
When both directions are needed, models derive both.

This avoids impossible trait bounds on reused `x-rust-type` targets.

## Non-serde derives follow the foreign types a model reaches

Generated models also derive `Debug`, `Clone`, and `PartialEq`. Direction does not
narrow these three. A bound on an `x-rust-type` target is forced
whichever way the data flows. The trait is for the consumer of the model, and not
for serde.

So the specification declares it, with `x-rust-derive` on the target schema. The generator then drops a trait the target lacks from every
model that reaches the target. It drops the same trait from every per-operation type
that holds one of those models. An absent key claims all three traits, so a
specification written before this key emits the same output as before.

The constraint travels up the reference graph, and the direction walk travels down
it. A reference points from a model to the model it holds, and a trait bound points
the other way. Both walks read the same graph.

## Vendor extensions

Supported keys:

- `x-rust-type`
- `x-rust-name`
- `x-rust-serde-skip`
- `x-rust-derive`
- Compatibility keys: `x-omitempty`, `x-order`, `x-deprecated-reason`,
  `x-enum-varnames`, `x-enumNames`

`x-go-*` keys are accepted but ignored.

## Combined output in one namespace

Generated models, per-operation types, server interfaces, and client interfaces
are split across a module tree, and the root file re-exports every module. One
namespace therefore still holds them all, and a consumer names any of them
through the root.

The split follows the concerns the generator already has, not the shape of the
document. Each operation gets a file per concern it touches, so a spec change
that adds an operation adds files instead of growing one. A `mod.rs` is never
written: every child is declared with an explicit `#[path]`, which resolves the
same whether the root is mounted with `#[path]` or as a plain `mod`, and which
leaves no directory module to clash with the root file.

If a generated per-operation type name conflicts with a component model name,
generation fails. Use `x-rust-name` or `response-type-suffix` to resolve it.

## One run reports every independent problem

A run does not stop at the first fault it finds. Component schemas are independent
of each other, so a fault in one says nothing about the next. The generator lowers
them all and reports the faults together.

```text
error: found 3 problems in the spec.
  1. `x-order` on `Alpha.id` needs a whole number, but the document gives a string
  2. `x-order` on `Beta.id` needs a whole number, but the document gives a string
  3. `x-order` on `Gamma.id` needs a whole number, but the document gives a string
```

Without this, a document with three faults costs three runs, because each run shows
one fault and hides the rest.

Two rules keep the report short and true.

A check whose result the rest of the run needs still stops at once. An unresolved
`$ref` is one example. A run that continues past it reports later faults that are
only effects of the first one, and the author reads a list that is mostly noise.

One fault is reported as itself. The count and the list appear for two or more.

## Type-name collisions fail fast

- **Go:** `oapi-codegen` adds a numeric suffix when two names collapse onto one
  Go identifier. The second type becomes `MyWidget2`.
- **Rust:** two component schemas that produce one Rust type name are an error.
  For example, `order-item` and `orderItem` both produce `OrderItem`.

A numeric suffix picks a public type name for the author. The name carries no
meaning, and the mapping from `MyWidget2` back to a schema is not clear to a
reader of the generated code. Worse, the number depends on document order, so a
later edit to the spec can move `MyWidget2` onto a different schema and change
the meaning of code that already compiles.

The generator therefore stops and names both schemas. The error also gives the
two remedies:

- Put `x-rust-name` on one of the two schemas. This records the name the author
  wants, and it changes that one schema only.
- Set `output-options.type-name-suffix`. The generator then adds that suffix to
  each colliding schema after the first. See
  [configuration](configuration.md#type-name-suffix).

One pass collects every collision in the document, so the report lists all of
them at once. Numbered suffixes remain in use inside an enum, where the variant
names belong to one type and a reader sees them next to their wire values.

A collision is an error only when the generated file holds both schemas. Default
pruning drops a schema that no generated operation reaches, and two dropped
schemas cannot collide in a file that holds neither of them. The check therefore
runs after pruning. With `output-options.skip-prune`, or with models-only
generation, the file holds every schema and every collision reports.

## Method-name collisions fail fast

The same rule covers the name of a generated method. Two `operationId` values that
differ only in case or in punctuation collapse onto one Rust name. For example,
`list-widgets` and `listWidgets` both give `list_widgets`. An operation with no
`operationId` takes its name from the method and the path, and two such paths can
collide as well.

Every artifact of an operation derives from that one name, so a collision emits a
duplicate trait method, response enum, and handler, and the router points both
routes at one handler. The generator stops and names both operations by method and
path.

There is only one remedy, and it is `x-rust-name` on one of the two operations. No
suffix option exists here, unlike `type-name-suffix` for a type name. A consumer
writes each method name into an `impl` block, so every method name stays the choice
of the spec author. See [extensions](extensions.md#operation-names).

Filtering runs before lowering, so an operation that
`output-options.exclude-operation-ids` removes claims no name and joins no
collision. One pass over the paths collects every collision, so the report lists all
of them at once.

## One namespace holds every generated type

Every generated type is re-exported from the root file, so one namespace holds
them all. Four kinds of type share it. These are the component models, the inline
schemas that the generator hoists, the per-operation types, and the generator
interfaces (`Api`, `Client`, and `ClientError`). Any two of them that take one
name emit two items with that name, which does not compile. One check therefore
holds one namespace and reports every name that two items take. Three cases reach
it.

A hoisted inline schema takes its name from the property path that encloses it. The
inline `bar` property of schema `Foo` gives `FooBar`, which is also the name that a
component schema `FooBar` gives. Name resolution compares `components` entries only,
so it cannot see this pair. The check reads the final item names instead.

An inline schema carries no name of its own, so `x-rust-name` on that schema has
nothing to override. The remedy acts on the component schema that encloses it, or it
moves the inline schema into a component of its own. This matches Go's
`oapi-codegen`, which documents `x-go-name` on a component schema and on a property,
and not on an inline schema. A member of a `oneOf` or `anyOf` list is the exception.
Its variant or typed accessor needs a name of its own. See
[Union variants](extensions.md#union-variants).

A per-operation type can take the name of a model. A schema named `<Op>Response` is
the common case.

A per-operation type can take the name of a generator interface. An operation named
`api` gives a response enum named `Api`, which is also the name of the server
interface trait. The interface name is fixed, so only the operation side can move. A
reserved name applies only when its target is requested, so a client-only run does
not reserve `Api`.

A per-operation type can also take the name of another per-operation type. Every
such name is a method name plus a fixed suffix, so a `response-type-suffix` such as
`Query` makes one operation's response enum take the name of a query-parameter
struct. Two types of one operation need a different suffix, because no method name
separates them. Two types of different operations take `x-rust-name` on one of the
two operations.

## A prelude name is not free

The section above is about two items that take one name. A model named `Option`
is a different failure. It emits one item, duplicates nothing, and passes every
collision check. It hides the prelude `Option` for the whole file instead, so
each `Option<String>` there reads as that struct and takes no argument. The file
stops compiling.

Five names carry this risk, because the emitted file writes them without a path:
`Option`, `String`, `Vec`, `Box`, and `Result`. A model that takes one of them
fails generation, and the remedy is `x-rust-name` or
`output-options.type-name-suffix`.

`Result` is held only when a server or a client is generated. Models alone name
no `Result`, so a models-only run accepts a schema of that name. This matches the
rule for `Api` and `Client`: a name is held only when the run writes it.

Within a target the check reads names, not uses, so it is wider than it has to
be. A spec with a schema named `Box` and no recursion writes no `Box<T>`, and it
would compile, but it is rejected all the same. The trade is deliberate. A false
rejection is loud and the hint gives the remedy on one line, while a missed use
site emits code that does not compile. The verdict also stays put: adding a
recursive schema later cannot turn an accepted name into a broken build.

`Ok`, `Err`, `Some`, and `None` are free, and belong on no such list, but the
reason is narrow enough to write down. Those name values. A **braced** `struct`,
an `enum`, and an alias each take a type name only, so `Ok(..)` in generated code
still finds the prelude. A **tuple** or **unit** `struct` would take the value
name as well, and a model named `Ok` would then hide the prelude variant.

The generator writes `pub struct Name {..}` at every site, so the rule holds. It
is an invariant rather than an accident, and `every_generated_struct_is_braced`
states it. The `combined_prelude_value_names` fixture compiles the adversarial
case: an operation references each of the four names, so none is pruned, and a
server and a client then write all four without a path beside them. The generated
file holds `Ok(Ok)`, `Ok(Some)`, and a `NotFound(None)` variant a few lines above
a plain prelude `None`.

## OpenAPI versions, and the version gate

The generator reads OpenAPI 3.0 and 3.1. Every document must declare a patch
release of one of them in its `openapi:` key. A document that declares any other
version is an error.

The generator does not read a document of another version as one it supports,
because the versions overlap. A newer document whose every construct also parses
as 3.0 would generate without a message. One newer construct in that same
document then fails with a message that names a YAML shape and not a version. The
gate reports the version instead.

The gate reads the `openapi:` key before it reads the rest of the document, which
is what makes the second case report correctly.

The gate applies to a referenced file as well. A file that `$ref` reaches is a
document of its own and declares its own version. A 3.1 file may serve a 3.0
document and the reverse, and each is read in the version it declares.

### One form for every version

The parser behind the generator, `openapiv3`, reads 3.0. A 3.1 document is
translated into its 3.0 form before anything else reads it, and the inspection,
the lowering, and the emitters see that one form. The translation lives in
`crates/oapi-codegen/src/dialect/`.

The translation is exact or it fails. Each 3.1 construct with a 3.0 counterpart
becomes that counterpart:

| 3.1                                               | 3.0                                    |
| ------------------------------------------------- | -------------------------------------- |
| `type: [T, "null"]`                               | `type: T`, `nullable: true`            |
| a `oneOf` or `anyOf` with a `type: "null"` member | the other members, `nullable: true`    |
| such a union with one other member                | that member, `nullable: true`          |
| `const: v`                                        | `enum: [v]`, typed by the value        |
| `exclusiveMinimum: n`                             | `minimum: n`, `exclusiveMinimum: true` |
| `$ref` beside other keywords                      | `allOf: [{$ref}]` beside the keywords  |
| `$ref` beside `properties` or `required`          | `allOf: [{$ref}, {type: object, …}]`   |
| a `true` schema                                   | `{}`                                   |
| `contentEncoding: base64`                         | `format: byte`                         |
| a non-JSON `contentMediaType` with no `type`      | `type: string`, `format: binary`       |
| a `text/` `contentMediaType` with no `type`       | `type: string`                         |
| no `paths`, an operation with no `responses`      | `paths: {}`, `responses: {}`           |

The union rules follow what 3.1 admits. A schema admits `null` when each keyword
it writes does, as JSON Schema validates `null`: a `type`, `const`, or `enum`
that holds `null`, the schema a `$ref` names, each member of an `allOf`, a member
of an `anyOf`, exactly one member of a `oneOf`, and a `not` that keeps `null` out.
A union reads its members and the keywords beside it as the document writes them.
A `$ref` is followed into the document it names, as written, and a `$ref` that
names itself reads as one that keeps `null` out. A schema whose nullability rests
on a chain of `$ref`s longer than the loader follows is an error. A `$ref` in a 3.0 document reads only the schema it names, since 3.0
ignores the keys beside it. A list of types with `null` makes the schema nullable
only when the rest of the schema lets `null` through too, and a custom type that
reads several types stays nullable. A union admits `null` only when
the keywords beside it let `null` through, and a `oneOf` in which two members
admit `null` keeps it out. A union that keeps `null` out drops it from the schema
that holds it and from each member's `nullable` and `enum`, and from the names `x-enum-varnames` and
`x-enumNames` give it. A member that then admits nothing, or that admits `null`
in a way the translation cannot take back, such as an untyped member, is an
error.
The one member left of a nullable union takes the union's place when the schema
says nothing else that constrains the value, or only keywords that each check the
value on their own, such as `maxLength`, and that the member does not write too. It joins an `allOf` beside the union,
and is otherwise the one member of an `allOf`. A member in an `allOf` gives its
`readOnly: true` or `writeOnly: true` to the schema too, since a field reads its
access from its own schema. A `contentMediaType` of JSON says
the value is JSON in any form, so such a schema stays untyped. A `contentSchema`
describes the content once decoded, and changes nothing. An integer past a bound
that is not an integer, such as `exclusiveMinimum: 0.5`, takes the next integer as
an inclusive bound. Such a bound at or past 2^53 is an error: parsing rounds it
to a float with no fraction, so the next integer is not known. A bound written as
an integer is read exactly.

A 3.1 document therefore generates the code its 3.0 spelling generates, byte for
byte. Parity fixtures pin this: each rewrites a 3.0 fixture in 3.1, and a test
asserts that both generate the same output.

A construct with no 3.0 counterpart is an error that names its location and a
remedy, and the generator does not read it as something close. A schema of two
types, a schema that admits only `null`, a `false` schema, and a `mutualTLS`
security scheme are such errors. So is a JSON Schema keyword that changes the
shape of a value, such as `prefixItems`, `patternProperties`, or `if`. A custom
`x-rust-type` reads the whole value, so these constructs are allowed below one. So
are they below a keyword the generator does not read, such as `contains` or
`contentSchema`, since no Rust type is generated there. The inspection reads
them the same way, and the keyword itself still warns.

Every error and warning of the translation and of the inspection names the node
where the document writes it. The translation rewrites a node after the nodes
inside it, so its own errors name the document's pointers. A rewrite that moves nodes, such as dropping a `null` member
or wrapping a `$ref`, records each move, and the inspection after the
translation reports through those records.

3.1 removed `nullable` and the boolean `exclusiveMinimum` and `exclusiveMaximum`.
A 3.1 validator ignores the first and rejects the second, so a 3.1 document that
keeps either means something other than its author wrote. Both are errors, and
the message gives the 3.1 spelling.

A JSON Schema keyword that only validates, such as `contains` or
`unevaluatedProperties`, leaves the Rust type faithful and produces a warning
that the generated code does not enforce it. Annotations such as `examples` and
`$comment` are omitted, as 3.0 annotations are.

A 3.1 document may declare `jsonSchemaDialect` or `$schema` as the OpenAPI base
dialect, under `base` or the date of one of its releases, or as JSON Schema
2020-12. Any other identifier is an error.

In 3.1 a `$ref` applies beside the keywords around it, so the 3.0 warning about
ignored siblings does not apply to a 3.1 schema. A keyword beside the `$ref` of a
parameter, a body, or a response is still ignored, apart from the `summary` and
`description` that 3.1 allows there. Each such keyword warns, and neither the
translation nor the inspection reads what lies below it.

### Adding a version

A version translates into the version before it, and the rest of the pipeline is
unchanged. Support for 3.2 is a translation from 3.2 to 3.1 in front of the
existing one, plus rows for the keys 3.2 adds. The key catalogue in
`crates/oapi-codegen/src/catalogue.rs` marks each key with the version that
defines it. The walk that the translation uses reaches the objects behind such a
key, and an older document that writes the key learns which version defines it.

A document must also declare no `webhooks:` key. That key carries operations,
and the generator emits no handler for them. Silence about the key reads as "the
document declares no such operation", so the generator rejects the key.

## Diagnose unhandled spec content

The generator inspects OpenAPI object keys before typed deserialization.
The inspection covers the root document and each referenced document that the
loader reads. It runs before filtering, so an excluded operation cannot hide an
invalid key.

The catalogue in `crates/oapi-codegen/src/catalogue.rs` distinguishes handled keys, annotations, and
unsupported features, for each OpenAPI version. An unknown key is an error with the document name and a
JSON pointer. An invalid object, map, or array structure is also an error.
The generator reports independent key errors together, before it writes
output.

A valid but unimplemented feature produces a warning. Examples include callbacks,
XML serialization, response links, server overrides, and body encoding options.
Existing errors remain errors. For example, an unsupported body type or a `not`
schema still stops generation.

Annotations that have no generated representation remain intentionally omitted.
These include document information, schema titles, external documentation, and
examples. Compatibility extensions with an `x-go-` prefix are also intentionally
ignored. Other unhandled extensions produce warnings.

OpenAPI 3.0 ignores each keyword beside a `$ref`, and in a 3.0 document each one
produces a warning. A `description` beside the `$ref` of a property is the exception. It
changes no value and no type, so the generator keeps it as the documentation of
the field. A cross-file `$ref` is not included, because it does not resolve at a
property.

Property names, schema names, security scheme names, and media types are data,
not fixed OpenAPI keys. Payloads in `example`, `default`, and example `value`
fields are also data. The inspection does not interpret their contents as
OpenAPI objects. However, it still inspects objects inside unsupported features,
such as callback operations.

Warnings also identify several limits of the current translation. These include
nullability and unconstrained fallback types. A union produces no note of its
own: it matches by the Rust types of its members, and the note on an unchecked
constraint already names every place where that read differs from the
document. Body selection reports discarded media entries.
The warnings expose these limits without changing the generated types.
The catalogue is not a complete OpenAPI value validator. Lowering still applies
its own value and combination checks.

Warnings go to stderr for library calls and CLI commands, including `--check`.
A warning alone does not change the exit code, unless the command line sets
`--deny-warnings`. With that flag, a run that reports a warning exits with code 1
and writes nothing. Drift and generation errors still make `--check` fail.

Configuration diagnostics use the serialized shape of `Config::default()`.
This keeps recognized configuration keys in the Rust types rather than in a
second catalogue. Dynamic `import-mapping` entries do not enter this comparison.

## A body must declare a content type the generator can represent

A request body must declare one of `application/json`,
`application/x-www-form-urlencoded`, `multipart/form-data`, or `text/plain`. A
response body must declare one of the first three of those. Multipart is absent
from the response list because `axum` has a multipart extractor and no multipart
response writer.

A body that declares `content:`, and no content type from its list, is an error.
Such a body is not a bodyless body. A bodyless response declares no `content:`
at all, and `204` is the common case. A response that declares
`application/pdf` states that a payload exists, so a bodyless variant for it
drops the payload without a message.

## Unknown fields follow `additionalProperties`

- `additionalProperties: false` gives `#[serde(deny_unknown_fields)]` on the
  struct. An unknown key in the input is an error.
- An absent `additionalProperties` key gives no attribute. An unknown key in the
  input is dropped, which is what serde does by default.
- An `additionalProperties` schema gives a flattened map field, which holds every
  unknown key.

The generator emits `deny_unknown_fields` only when the struct also derives
`Deserialize`. The `Serialize` derive does not read the attribute.

An `allOf` object merge unions required names and intersects duplicate scalar
properties. Numeric bounds and string lengths use the tighter limits.
Compatible string and integer enums narrow to their common values.
Nullability on duplicate properties requires both definitions to permit null.

Each closed member must declare every merged property. Otherwise, generation
fails, including when the forbidden property is optional.
The merged struct preserves `additionalProperties: false`.
Schema-valued additional properties and object property-count constraints
produce an error during a merge.
An unconstrained or typed map inside a single-member `allOf` retains its map representation.
Empty closed objects remain structs and reject additional properties.
References through different aliases can share the same composite definition.

An absent format, pattern, or `multipleOf` retains the other member's constraint.
Conflicting specified values, property types, or metadata produce an error
instead of an order-dependent override.
Composite overlaps require identical definitions. Enum intersections with
nullability, scalar constraints, or positional variant names are unsupported.
String enum intersections with formats are unsupported.
Integer enum formats retain their representation limits.
Nullable formatted-string constraints are also unsupported.
Member access flags, defaults, extensions, discriminators, and nullability
cannot be flattened. Single-reference aliases and nullable wrappers retain
their existing target behavior.
This bounded schema intersection is not a full JSON Schema validator.

A query-parameter struct also drops the key. A query string commonly carries a
parameter that the document does not declare, such as one that a proxy or an
analytics tool adds. A denial there rejects a whole request that the document
permits.

## A recursive type gets a `Box`

A schema may refer to itself, directly or through other schemas. Written out as
it stands, `Node { child: Node }` is a type that holds itself, and rustc rejects
it with `E0072`. The generator inserts a `Box` on the field that closes the
cycle, which is the fix rustc itself suggests.

A field holds its type when the size of that type counts towards the size of the
struct:

- `Vec<T>` and `HashMap<String, T>` keep their elements on the heap. They hold
  nothing, so a cycle through an array or a map already has a size and gets no
  box.
- `Option<T>` stores its `T` inline. `Option<Node>` inside `Node` is just as
  infinite as `Node`, so it becomes `Option<Box<Node>>`. Making a recursive
  property optional does not fix anything on its own.

Every edge on a cycle gets a box, and not one chosen edge. One box is enough for
rustc, but the choice would fall out of the order the items sit in, so two
schemas that refer to each other would get a box on whichever came first. Boxing
both states the same fact about both.

`Box` is invisible to serde, so the wire format does not change.

The one cycle this cannot fix is a cycle of `$ref`s that declare nothing else.
Each such schema becomes a type alias, and `type A = B; type B = A;` is an error
(`E0391`) that no indirection removes. The generator reports it and names the
schemas on the cycle.

## An integer `enum` becomes a real enum

`enum` on an `integer` schema gives a Rust `enum`, and not a bare `i64`. Each
value becomes a unit variant with the value as its discriminant.

```yaml
Priority:
  type: integer
  enum: [1, 2, 3]
```

```rust
#[serde(try_from = "i64", into = "i64")]
#[repr(i64)]
pub enum Priority {
    Value1 = 1,
    Value2 = 2,
    Value3 = 3,
}
```

The `repr` follows the `format`, so `int32` gives `i32`. A generated
`From` and `TryFrom` pair carries the value, and the wire form stays a bare
number. A number the document does not list fails to deserialize, and the message
names the type and the value.

Each `serde` key drives one trait, so the generator writes `try_from` only with
`Deserialize` and `into` only with `Serialize`. A response-only model therefore
gets `into` alone.

A default variant name comes from the value: `1` gives `Value1`, and `-1` gives
`ValueMinus1`. These names are poor, so give `x-enum-varnames` as a string enum
does.

An `enum` names each value once. A repeat is an error, for a string enum and an
integer enum alike. Two integer variants cannot share one discriminant
(`E0081`), and two string variants that share one `rename` leave the second
unreachable. An integer value the `repr` cannot hold is an error for the same
reason: the literal does not fit.

A `number` or `boolean` `enum` still lowers to a bare `f64` or `bool`. A float is
not a legal discriminant, and a boolean enum names nothing useful.

## Union matching follows Rust deserialization

`oneOf` and `anyOf` have different default representations. Both changes break
compatibility with first-match deserialization.

A `oneOf` remains a tag-free Rust enum. Its deserializer tries each Rust payload type against a shared reference to a `serde_json::Value`.
Exactly one decode must succeed. Zero successes and multiple successes produce an error.
The implementation returns the decoded variant without a payload clone. Repeated alternatives count separately.

Union recursion must pass through an object property or array element. The generator rejects cycles through only unions and aliases to prevent infinite deserialization.

Discriminator mappings affect variant names only. They do not filter alternatives or add discriminator properties to serialized payloads.
A discriminator field affects decoding only through its Rust representation.

An `anyOf` becomes a struct with a private `serde_json::Value` field.
In deserialize-capable directions, `TryFrom<serde_json::Value>` requires at least one successful Rust alternative decode and returns `Result<Self, serde_json::Error>`.
`Deserialize` delegates to this constructor. Serialization preserves the full JSON value, including unknown properties and properties from other matches.
It does not preserve source whitespace, object key order, or duplicate keys.

The wrapper exposes these methods:

- `as_value()` borrows the full JSON value without mutation.
- `into_value()` consumes the wrapper and returns the full JSON value.
- In deserialize-capable directions, `as_<alternative>()` returns `Result<T, serde_json::Error>`.
  Each call decodes that alternative from the stored value. An error means that this Rust type cannot decode the value.

Serialize-only wrappers instead provide `From<serde_json::Value>` as an explicit, unvalidated constructor.
They have no typed accessors and require no payload `Deserialize` implementation.
They have no public raw field or mutable raw accessor.
An accessor name that conflicts with another method produces a generation error.

### Deliberate limits

Constraints affect matching only where the Rust representation enforces them. There is no separate schema validation engine.
A constraint that no generated code checks produces a warning at its own position, and that warning is the one signal of a match count the document would not give. A union produces no warning of its own, with one exception: a `oneOf` whose two members are the same schema, apart from their descriptions at any depth, admits no value of that shape, and that is reported whichever type reads the value.

Two schemas with disjoint numeric bounds can lower to aliases of the same Rust type.
Both aliases accept the same values, so their `oneOf` rejects those values as ambiguous.
An integer JSON value can also decode as both `i64` and `f64`.
Objects with both required property sets can match two alternatives when serde discards unknown properties.
Nullable types and merged `allOf` objects retain their existing representation limits.
Foreign `x-rust-type` implementations determine their own decoding behavior.
Request and response projections retain their directional traits. Matching needs no additional payload `Clone`, `Debug`, or `Serialize` implementation.

A variant takes its name from `x-rust-name`, else from the type a `$ref` names,
else from the type an inline member holds when it hoists none of its own. An
inline member that hoists a type gets no name from the generator, and generation
stops until the author gives one. A position would name it, but a position
carries no meaning and it moves: swapping two members would point one name at the
other shape and change what already-compiling code means. This is the argument
that [type-name collisions](#type-name-collisions-fail-fast) already make.

## A `minimum` of zero or more gives an unsigned type

OpenAPI has no unsigned format. `format` gives the width of an integer, and
`int32` and `int64` are both signed. So a document that holds a count, a
percentage, or an identifier has one place to say the value is never negative:
`minimum`.

The generator reads it. `format: int32` with a `minimum` of zero or more gives
`u32`, `int64` gives `u64`, and an integer with no `format` gives `u64` where it
gave `i64`. A negative `minimum`, or no `minimum` at all, leaves the type signed.
Any bound at zero or above says the same thing about the sign, so `minimum: 5`
gives an unsigned type too. `exclusiveMinimum` counts as well: a whole number
above `-1` is zero or more, so the generator folds the flag into the bound
beside it and reads the result.

The type then states the rule, and a reader needs no check to know it. This also
carries a round trip: a code-first generator writes `minimum: 0` because the Rust
type was unsigned, so reading it back returns the type the author started with.

The bound stays a bound. It still becomes a check where the value comes in,
except where the type already refuses every value the check would reject: a
`minimum` of zero on an unsigned type writes nothing, because no value fails it.
This is the rule `minLength: 0` already follows. The same holds at the other
end, so a `maximum` of 2147483647 on `i32` writes nothing. A bound with values
left to reject still writes its check.

A value below zero is still rejected, by serde rather than by a generated check,
so the message names the type instead of the bound.

Folding a flag into the bound beside it can carry that bound past the end of the
type. `maximum: -2147483648` with `exclusiveMaximum` on `int32` asks for a value
below where `i32` starts, and no value answers. The generator refuses the
document, because the code it would write refuses every request. A `minimum`
above a `maximum` reads the same way and gets the same answer, as does a pair of
bounds that meet on one value an `exclusive` flag then leaves out. These two last
readings need no type, so a `number` takes them as an `integer` does. A bound the
author writes out of range is a separate fault, and it keeps the message about
width.

An integer `enum` takes its `repr` the same way, so `format: int32` with a
`minimum` of zero gives `#[repr(u32)]`. A negative value in that `enum` and a
`minimum` of zero disagree, and no Rust type holds both, so the generator names
the fault instead of writing a file that does not build.

A `default` follows the type. An unsigned field reads its `default` as unsigned,
which refuses a negative value and reaches the whole range of `u64`, above where
`i64` stops.

## Value constraints are checked when the value comes in

A schema can narrow the values it accepts with `pattern`, `minimum`, `minItems`,
and ten more keywords. The generator writes these as checks, and serde runs them
while it reads the value. A bad value fails to parse, so it never reaches a
handler.

The check runs on the way in only. A model that carries a response gets no check,
because the code that builds the response owns the value. This is the
same rule the derives follow: a direction the output does not use costs nothing.

A field with a check takes `#[serde(deserialize_with = "...")]`, and the struct
takes the function beside its defaults. `deserialize_with` makes serde read the
field even when the payload omits it, so an optional field without a `default`
also takes a bare `#[serde(default)]`. Without it, an absent optional field
fails to parse.

A length counts characters, not bytes, as JSON Schema states. The check reads one
character past the bound and stops there, so a long string from an untrusted
caller costs the bound and not its own length. A `minLength` of zero writes no
check, because no string fails it.

`uniqueItems` applies to a list of scalars only, because a model that reaches a
foreign type can lose `PartialEq`. A hashable element goes into a set, which
reads the list one time. A `f64` has neither `Eq` nor `Hash`, so a list of them
compares each pair instead. That costs the square of the length, and a server
takes the list from an untrusted caller, so write `maxItems` beside
`uniqueItems`.

`minProperties` and `maxProperties` reach a map only. A struct declares its
properties, so the count is already fixed when the file compiles.

A `pattern` becomes a `regex::Regex`, built one time and held. OpenAPI writes a
pattern in ECMA-262, which has look-ahead and back-references. Rust regular
expressions have neither. So the generator reads every pattern at generation
time and stops on one it cannot hold, rather than write a file that does not
build. This is also why the `expect` beside the built regex cannot fire.

A `$ref` to a constrained scalar makes a type alias, and an alias carries no
serde attribute. The field that names the alias takes the checks instead. A
target with an `enum` or an `x-rust-type` is left alone: there the name and the
type below it are not the same thing.

A constraint on a schema that no field holds has no check, and it produces a
warning. A schema below an `x-rust-type` produces none, because the custom type
reads the whole value and no generated code could check it there; the same
holds for the other notes about what the lowering would not enforce. The
exception is a schema that the parameter lowering, the inline body lowering, or
the multipart lowering reads by type. The inspection finds those from what the
run lowers: for each operation the run keeps, its parameters, including the
path item's own unless the operation overrides them, a header without case,
its request body, and its responses, each followed through any chain of
component references, and each body or response through the media entries the
body selection keeps, the first of each supported kind. A parameter's schema
counts, except for the headers the framework owns; a component a parameter
names counts through any alias chain; an inline body or response schema
counts; and the fields a multipart body sends count, a `readOnly` one not
among them, whether the mark sits on the field or on the schema it names. Each
counts together with what it reaches through `items`, `additionalProperties`,
and a one-member `allOf`. Those lowerings do not read the extension, so the
notes stay there, even below a replaced schema. A body or response that names
a model reuses it, and the model reads the extension, so it is not an
exception; nor is a form-encoded body. A models-only run lowers no operation
and reads nothing by type. A `$ref` into another document is carried to the
inspection of that document, which reads the components so reached and nothing
else of its own, because the run lowers the root document's operations only.
Those uses are settled across every document before any of them is inspected,
so the order in which the documents are read changes nothing, and a parameter's
identity for an override is read across documents the way the resolver reads
it.

A type alias, an array item, and an inline body schema are examples of a
schema that no field holds. Two uses produce no warning. When the run generates
the server, the schema of a query parameter in an operation the run keeps
becomes a field of the query struct, which checks it; a client only writes a
query, so a run with no server keeps the warning, and so does an operation the
filters remove. An integer whose only constraint is `minimum: 0` becomes an
unsigned type, which refuses a negative value at every use.

A rule that cannot reach its type is an error, not a silence. A `format` of
`date`, `date-time`, `uuid`, `byte`, or `binary` names a type that is no longer a string,
so a `pattern` there reads nothing once the value is parsed. An `x-rust-type`
does the same. `minProperties` on a schema that names its properties, and
`uniqueItems` on a list of models, cannot run either. Each stops the run and
names the way out, because a rule the document states and the code drops is worse
than no rule at all.

## A direction mark projects a model onto its direction

`readOnly` and `writeOnly` mark a direction, not a value. A `readOnly` property
travels in a response, and a request must not send it. A `writeOnly` property
travels in a request, and a response must not send it. A property that sets both
marks is an error, because no direction is left to carry it.

A property can name a marked schema through a `$ref`, and it then takes the mark
of that schema. A one-member `allOf` around the `$ref` names the same schema, so
it takes the same mark. A document writes that form to put a `description` or
`nullable` beside the reference.

A serde attribute cannot state this. The same `Order` type can reach a request
body and a response body, so an attribute that is right for one is wrong for the
other. The side does not settle it either. A server reads a request and writes a
response, and a client does the reverse.

So each model drops the properties that its direction does not carry. When one
direction reaches a model, the model keeps its name. An `Order` that only a
response carries keeps the name `Order` and drops each `writeOnly` property. A
`readOnly` property costs that model nothing, so a read-only API generates what
it generated before the marks were there.

When both directions reach a model, one name is not enough. `Order` then becomes
`OrderRequest`, which has no `readOnly` property, and `OrderResponse`, which has
no `writeOnly` property. A parameter, a request body, and a multipart part take
the request shape. A response body and a response header take the response
shape.

The split spreads along model references. A model that holds a split model and
that both directions reach cannot keep one name either, because its field type
differs per direction. A holder that one direction reaches keeps its name, and
only its field type follows the split. So a response-only `Page` keeps the name
`Page` and holds an `OrderResponse`.

A models-only run splits every marked model, because it has no operation to give
a direction. The run that consumes those models does know the direction and
picks the shape it needs.

A new operation can rename a model. A `POST` that sends an `Order` gives that
model a second direction, so the one name becomes two. The model gains a second
shape at that point, so the two names report what the document now states.

The two names go through the same checks as any other type name. A schema named
`GetWidget` gives a `GetWidgetResponse` shape, which the response enum of a
`getWidget` operation also claims. That is reported, and `x-rust-name` or
`output-options.response-type-suffix` gives the way out.

A `required` property needs no separate rule. The shape that must not send the
property does not declare it at all, so the requirement applies only where the
property exists. This is what the OpenAPI specification states.

An `import-mapping` reference to a marked schema is an error. Two runs make a
composed crate, and only one of them holds the operations. The other run is a
models-only run, so it emits two names for that schema. A reference by name
alone cannot say which of the two it means.

## A `default` removes the `Option`

An optional property with a `default` lowers to a plain `T`, not `Option<T>`. A
`#[serde(default = "..")]` attribute points at an associated function:

```rust
pub struct Widget {
    #[serde(default = "Widget::default_count")]
    pub count: i64,
}

impl Widget {
    fn default_count() -> i64 {
        10
    }
}
```

The document says the value is `10` when the key is absent. So the field always
holds a value after a parse, and an `Option` there only ever holds `Some`.

The function is associated, not free. This keeps it out of the crate root, where
every generated type lives. Field names are unique within a struct, so these
names are unique too.

A nullable property uses `Nullable<T>`. A non-null default fills its
`Nullable::Value` variant. The parser discards `default: null`, so it cannot
fill an absent property with explicit null. The generator reports this limitation.

The generator ignores a `default` on a **required** property. A required property must remain present.

Supported defaults include strings, numbers, booleans, string enum values, empty arrays, and empty maps.
An empty object means a map from `additionalProperties`, not a struct with named properties.
Unsupported defaults on non-nullable properties produce errors. Unsupported defaults on nullable properties produce warnings and are ignored.
A default of the wrong type or outside the Rust integer range remains an error.

A query parameter follows the same rule. A `default: 20` on `limit` gives a
plain `i32` field. The default applies when the request omits `limit`. An empty
`?limit=` is not an omission. It is the text `""`, and a parse of it into an
`i32` fails.

## Property presence and nullability

Presence and nullability are independent:

| Schema                 | Rust field            | Accepted JSON states   |
| ---------------------- | --------------------- | ---------------------- |
| Required, non-nullable | `T`                   | Value                  |
| Optional, non-nullable | `Option<T>`           | Absent or value        |
| Required, nullable     | `Nullable<T>`         | Null or value          |
| Optional, nullable     | `Option<Nullable<T>>` | Absent, null, or value |

`Nullable::Null` represents JSON null. `Nullable::Value(value)` represents a value.
An absent optional field becomes `None`. An explicit null never becomes an absent field.
Serialization omits `None` and retains `Some(Nullable::Null)`, which supports PATCH round trips.
An optional field with a non-null default uses the default when absent, as described above.

Nullable named schemas remain aliases. Named objects and enums have a separate
`Value` type for their non-null representation. References, array items, and map values retain nullability.
The recursion pass inserts `Box` through both presence and nullability wrappers.

Inline JSON request and response bodies retain nullability for primitives, arrays, and maps.
A single-member `allOf` can wrap a body reference with `nullable: true`.
The generator emits and reserves the `Nullable` helper only when a model or body needs it.
Package output imports the helper from the models module, even without component models.
Inline nullable parameters and non-JSON body schemas produce warnings because their wire formats have no supported null representation.

`x-rust-type` replaces the value type, not its presence or nullability.
`x-rust-serde-skip` disables these rules for the skipped field.
Skipped fields need no generated deserializer or default function.
An `x-rust-type` override also stops inherited `allOf` constraints and produces a warning.
`x-omitempty: false` can serialize an absent field as null, so it does not preserve PATCH states.
Unconstrained schemas and custom types can accept null themselves.
Union matching and allOf merging retain their documented limitations.

Constraints on nullable custom types, formatted strings, enums, and objects with named properties produce warnings instead of generated checks.
For optional nullable properties, unsupported defaults produce warnings and leave the property optional.
This includes non-empty collections, custom types, formatted strings, integer enums, and composed schemas.
Defaults on referenced schemas do not fill absent properties.
The raw-document diagnostic reports null defaults before the OpenAPI parser discards them.

## The server names its security but does not enforce it

A document's `security` says which credential an operation expects. The
generated `Api` trait says so too: a protected method carries a `# Security`
section naming each scheme and where its credential sits, for example a bearer
token in the `Authorization` header or an API key in the `X-API-Key` header. An
operation with `security: []` carries no such note, so a public operation is
easy to tell from a protected one.

The generator stops there. It emits no check, no extractor, and no middleware.
Verifying a credential needs knowledge only the application has: which signing
key, which issuer, which claim names which user, and what a failure should
return. Guessing any of that would produce a check that looks real and is not,
which is worse than none.

Enforce it outside the generated code, in a `tower` layer around the router. A
trait method takes only the parameters the operation declares, so the credential
never reaches it: a bearer token or an API key is not an OpenAPI parameter. Pass
whatever the layer works out, such as a user identity, through the state your
`Api` implementation already holds, or through a request extension the layer
inserts.

The listed schemes are a union, not a rule. A document can require two schemes at
once, or offer a choice of several, and the generated list flattens both into the
same set of names. Past one name, read the document's `security` for the exact
rule.

This also holds for schemes the client refuses, such as OAuth2. A server reads
credentials rather than sending them, so nothing is rejected; the doc comment
names the scheme and leaves the rest to the implementation.

## Config compatibility

YAML config keys mirror `oapi-codegen`.
Unknown keys are ignored.

## Output types are `non_exhaustive`, input types are not

`#[non_exhaustive]` stops a struct expression outside the crate altogether, even
one with `..Default::default()`. On an enum it costs much less: variant
construction stays open, and only an exhaustive `match` must add a catch-all
arm. The two cases therefore get different answers.

The IR enums and `Error` carry the attribute. A caller reads these and matches
on them, so a new IR node or a new error must not break that caller's build.

The IR structs do not carry it, and neither do `Config`, `Generate`,
`OutputOptions` and `Targets`. A caller builds all of these: the config types
name a run, and `emit_module` takes an IR, so a hand-built `Module` is a
supported input. The attribute would leave these functions with no reachable
input at all. They derive `Default` instead, so `..Default::default()` absorbs a
new field. `tests/api_stability.rs` holds both halves of this rule.

The attribute has no effect inside the crate, so the generator's own matches on
`Error` and on the IR stay exhaustive and still fail to compile when a variant
arrives. Only the `hints_for` match in the binary takes a catch-all, because the
binary is a separate crate.

## Explicit invocation

- **Go:** A bare command can generate output from defaults.
- **Rust:** You must pass `--config-file`. The config must enable at least one
  artifact. You must set output with `--output-file` or config `output:`.

If generation produces no code, the tool fails with guidance.
