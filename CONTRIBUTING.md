# Contributing

## Before you write code

Open an issue first for a new feature or a change of behavior. A short
discussion saves a large rewrite.

## The loop

```sh
make help    # every target
make lint    # clippy, rustdoc, rustfmt, prettier
make test-unit
make verify-generated
```

`make lint` runs `cargo fmt` on nightly. `rust-toolchain.toml` pins the rest.

## The repository holds generated files

A change to the generator changes its own output. Three paths hold that output:

- `crates/oapi-codegen/tests/generated`
- `examples/bookstore/generated`
- `docs/cli.md`

Run `make verify-generated` before you open a pull request. It regenerates all
three and fails on a difference. CI runs the same target.

## A new construct needs a row and a fixture

`TEST_TABLE` in `crates/oapi-codegen/tests/coverage.rs` lists every OpenAPI
construct. Each one is Supported, Unsupported, Ignored, or Planned. Nothing is
unknown, and a test fails when a construct has no entry.

A new fixture needs four registrations, or the tests fail:

1. Its row in `TEST_TABLE`.
2. Its stem in the matching fixture list, such as `COMBINED_FIXTURES`.
3. Its stem in the matching `generated_tests!` macro call.
4. Its module in `tests/generated.rs`.

A fixture in a newer OpenAPI version that rewrites a 3.0 fixture needs only an
entry in `PARITY_FIXTURES`. The test asserts that both generate the same code,
so the 3.0 fixture's committed output covers both.

## A new OpenAPI version

The generator reads every version through its 3.0 form. Read
[the design](docs/design.md#openapi-versions-and-the-version-gate) first. A new
version needs:

1. A `Dialect` variant and its translation module in
   `crates/oapi-codegen/src/dialect/`. The translation rewrites what the version
   adds and hands the document to the translation of the version before it.
2. A row in `crates/oapi-codegen/src/catalogue.rs` for every key the version
   adds, marked `.since(...)` with the version.
3. `TEST_TABLE` rows prefixed with the version, such as `oas31.`, and parity
   fixtures that rewrite existing 3.0 fixtures in the new version.
4. The version in `.github/openapi-versions.json` and in the README support
   table.
5. The bookstore example in `examples/bookstore` rewritten in the new version,
   which the example always shows. Its generated code must not change, and
   `make verify-example` checks that.

## Commits and branches

Base your branch on `develop`. Only `main` carries stable releases.

Write commit messages in the
[Conventional Commits](https://www.conventionalcommits.org) form. `commitlint`
checks them, and each line has a limit of 150 characters.

Dependency updates use the `deps` scope. Cargo updates use `build(deps)`, and
GitHub Actions updates use `ci(deps)`. semantic-release groups these commits
under `Dependency Updates`.

## Bug reports

Give the smallest specification that shows the problem. This tool reads a
specification, so a report without one is hard to act on.
