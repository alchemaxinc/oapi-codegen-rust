# oapi-codegen-rust

Generate idiomatic Rust APIs and clients from OpenAPI 3 specifications, inspired by
[`oapi-codegen`](https://github.com/oapi-codegen/oapi-codegen).

## Quickstart

```sh
cargo install oapi-codegen
```

From this repository's root (e.g., after cloning), try the included bookstore example:

```console
$ oapi-codegen --config-file examples/bookstore/oapi-codegen-server.yaml examples/bookstore/openapi.yaml
✓ wrote generated/restapi.rs and 15 modules beside it
  note: add the crates the generated code references to Cargo.toml:
      serde = { version = "1.0.230", features = ["derive"] }
      serde_json = "1.0.157"
      http = "1.6.0"
      axum = { version = "0.8.9", features = ["multipart"] }
      axum-extra = { version = "0.12.6", features = ["query"] }
      # or:
      cargo add serde@1.0.230 --features derive
      cargo add serde_json@1.0.157
      cargo add http@1.6.0
      cargo add axum@0.8.9 --features multipart
      cargo add axum-extra@0.12.6 --features query

```

See [docs/](docs/) for installation, configuration, and extensions.

## Justification

This project aims to fill a gap that does not seem to have an established solution in the Rust ecosystem: Generating API
servers and client boilerplate directly from OpenAPI specifications.

The project takes inspiration from [`oapi-codegen`](https://github.com/oapi-codegen/oapi-codegen) and aims to provide a
similar experience for Rust developers. Since Rust has substantial differences from Go, some key design decisions
differ:

### Design differences

- `axum` only — no multi-framework generation.
- One server mode: a typed `trait Api` (comparable to Go's strict server) — no unstructured handler variant.
- Typed status-code response enums instead of response structs.
- Token-based generation (`quote`/`syn`), not user-overridable `text/template`.
- Blocking `reqwest` client — no async runtime forced on consumers.
- Reuses your `oapi-codegen` YAML config — unknown keys produce warnings and are ignored.
- Explicit over implicit: `--config-file` is required, and an output path must be given via `--output-file` or the
  config's `output:` key; empty generation fails loudly (Go defaults these and prints to stdout).
- Fails fast where Go assumes: where `oapi-codegen` silently defaults, guesses, or ignores an ambiguity, this generator
  stops with a guided error and lets a person decide. For example, two schemas that produce one Rust type name are an
  error, and Go writes `MyWidget2` instead. A `<Op>Response` enum that clashes with a same-named schema, and a path
  parameter that does not match the path template, are errors for the same reason. The generator surfaces the decision
  and does not bake in an assumption.
- `x-rust-*` vendor extensions; `x-go-*` keys ignored.

See [design decisions vs. Go](docs/design.md) for the rationale.

Otherwise, the project strives to be a faithful drop-in from the Go-based version in as idiomatic Rust as possible, with
similar command-line interface and configuration options.

### OpenAPI Version Support [^openapi-versions]

Adding full support to all OpenAPI versions is not trivial, and is done in iterations which all require various design
decisions to support.

| Version | Status    | Notes                                                                                          |
| ------- | --------- | ---------------------------------------------------------------------------------------------- |
| v3.0.0  | Supported | Supported in [`v1.0.0`](https://github.com/alchemaxinc/oapi-codegen-rust/releases/tag/v1.0.0). |
| v3.1.0  | Supported | Supported in [`v2.0.0`](https://github.com/alchemaxinc/oapi-codegen-rust/releases/tag/v2.0.0). |
| v3.2.0  | Planned   | Tracking [here](https://github.com/alchemaxinc/oapi-codegen-rust/issues/66).                   |

[^openapi-versions]: This table and the tracking issues are maintained automatically by the [OpenAPI version check workflow](https://github.com/alchemaxinc/oapi-codegen-rust/blob/main/.github/workflows/check-openapi-versions.yml), which probes the [upstream spec releases](https://github.com/OAI/OpenAPI-Specification/releases) against [`.github/openapi-versions.json`](https://github.com/alchemaxinc/oapi-codegen-rust/blob/main/.github/openapi-versions.json).

## Upgrading to 3.0

3.0.0 fixes `format: byte`. Releases before it generated `Vec<u8>` for these strings, which JSON writes as an array of
numbers. The OpenAPI specification says the value is base64 text. A string with `format: byte` is now `Base64Bytes`, a
type the generator emits, and it reads and writes base64. A string with `format: binary` stays `Vec<u8>`.

Code that uses a `format: byte` field needs these changes:

- Build the value with `Base64Bytes::from(bytes)` or `bytes.into()`, where `bytes` is a `Vec<u8>`.
- Read it as a `Vec<u8>` through `Deref`, or take the vector with `Vec::from(value)`.
- A `oneOf` or `anyOf` member that is a `format: byte` string is now the variant `Base64`. It was `Bytes`, which is now
  only the name for `format: binary`.
- The generated code needs `base64` with the feature `std`. The CLI prints the dependency line.

The value on the wire changes too:

- In JSON, a peer that sent or expected an array of numbers must send or expect base64 text.
- In `multipart/form-data`, a `format: byte` part is now a text part that holds base64. It was a file part with the raw
  bytes and a file name. Use `format: binary` for a file.
- A `oneOf` of a `format: byte` string and a plain string is now ambiguous for most text, since much text also reads as
  base64. Such a value fails to read where the plain string used to win. A `pattern` on the plain string does not help,
  because a union member's `pattern` is not checked. Use `anyOf`, which accepts a value that matches both, or give the
  plain string an `enum` of values that do not read as base64.

## Upgrading to 2.0

2.0.0 marks a breaking change that 1.5.8 shipped as a patch release by mistake: the generated code moved from `chrono` to
`jiff`. Releases 1.5.8 through 1.6.0 are yanked from crates.io, so a `^1` requirement resolves to 1.5.7, the last release
that generates `chrono` types. `cargo install oapi-codegen --version` refuses a yanked version, so a pin to one of those
releases must move to 2.0.0, or to 1.5.7 to keep `chrono`. OpenAPI 3.1 support, which 1.6.0 added, is in 2.0.0.

Code that uses the generated types needs these changes when it upgrades from 1.5.7 or earlier:

- A string with `format: date-time` is `jiff::Timestamp`. It was `chrono::DateTime<chrono::Utc>`.
- A string with `format: date` is `FullDate`, a type the generator emits. It wraps `jiff::civil::Date`. It was
  `chrono::NaiveDate`. Build one with `FullDate::try_from(date)`, and read one with `jiff::civil::Date::from(full_date)`
  or by dereferencing it.
- The generated code needs `jiff` with the features `std` and `serde`, in place of `chrono`. The CLI prints the
  dependency line.

See [Dependencies](https://github.com/alchemaxinc/oapi-codegen-rust/blob/main/docs/configuration.md#dependencies) for how each type reads and writes its values.

## Documentation

> [!NOTE]  
> These documents are primarily written by LLMs and are not intended for human reading. This project aims to be self-explanatory
> through a sharp focus on TUI UX and guided error messaging. The documentation exists to help guide LLM context where needed.
> They have been checked and verified by humans, and can be read if interested.

- [Installation](docs/installation.md)
- [Build workflow](docs/workflow.md)
- [Configuration](docs/configuration.md)
- [OpenAPI extensions](docs/extensions.md)
- [Design decisions vs. Go](docs/design.md)
