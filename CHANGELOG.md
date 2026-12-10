# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added

- A test compares `wesley-rust` with Wesley's built-in Rust emitters on every GraphQL file in Wesley's repository at commit `713a6cd0` (flyingrobots/wesley#1083). Of 47 files, Wesley lowers 36 and rejects 11, for which neither emitter runs. Models: 12 are identical bytes, 23 differ only in layout, and 1 has renamed types. Codecs: 21 differ only in layout and 15 differ by accepted differences. The files exercise, for example, no self-holding type, colliding name, field named `self`, `super` or `crate`, or acronym field; the README gives the limits and each result under "Parity with Wesley's built-in emitters". The test also fails if the reviewed report holds a result that is not one of the accepted kinds. The accepted differences from built-in output follow; the last two are source-breaking for code that moves from the built-in emitters:
  - **Layout.** `prettyplease` chooses indentation, line breaks, blank lines, trailing commas, and braces around a one-expression `match` arm or closure body.
  - **Encoders passed directly.** `|writer, x| enc_date(writer, x)` is `enc_date`. The bytes written do not change.
  - **`Float` converted at the codec boundary.** Codecs write `value as f32` and read with `.map(f64::from)`, because the model holds `f64` and the wire holds `f32` (#3). The built-in codec for a `Float` field does not compile against its model.
  - **Custom scalar codec names (source-breaking).** An acronym in a custom scalar's name stays one word, so a scalar named `UUID` calls `enc_uuid` and `dec_uuid`, which were `enc_u_u_i_d` and `dec_u_u_i_d`. Neither emitter generates these functions (flyingrobots/wesley#1034), so code that supplies them must rename them.
  - **A field that starts with an underscore (source-breaking).** The operation types for `Query._cli` are `QueryCliRequest` and `QueryCliResponse`, which were `QuerycliRequest` and `QuerycliResponse`, and their codec functions are `encode_query_cli_request` and the like. Names on the wire do not change.

- Browser JavaScript can generate Rust model declarations from Wesley IR through the `wesley-rust-web` Wasm binding. The browser check compares its output with the CLI and checks both malformed and unsupported IR.

- `wesley-rust` reads released Wesley IR from standard input or a file. It
  emits Rust models in JSON Lines by default and as Rust source with `--human`.
- Pass `--operations` with Wesley's operation listing to generate bindings
  for standard or custom operation roots. Pass `--le-binary` to emit codecs
  for the same IR and operation listing.
- Machine help publishes the versioned result, error, help and schema records.
  `--schema` publishes the schemas on their own.

### Changed

- The standalone Rust emitter now builds the little-endian codec planner from its own workspace. Generated source and wire layout are unchanged.

- The emitter uses `wesley-ir` 0.4.0-alpha.2. The model and operation binding
  printer uses `syn` and `prettyplease`, which indent fields and adjust blank
  lines while preserving the generated types and wire names.
- The little-endian binary codec printer also uses `syn` and `prettyplease`.
  Rust output wraps long signatures, calls and closures and adjusts blank
  lines. Codec calls pass an encoder directly when its argument type matches
  the callback, leaving the binary wire format unchanged.

### Fixed

- Keep operation root models and their codecs when generated data or operation
  bindings refer to them. Runtime imports get distinct names when they
  would shadow a model.
- Diagnose missing `--operations` values before reading an input stream.
- `--le-binary` generates codecs for an operation argument that is non-null
  and has a default, such as `limit: Int! = 10`, instead of refusing it (#17).
  Such an argument is optional on the wire, as a nullable one is: a `0x00` tag
  when it is omitted, or `0x01` and the value. The default value is not part of
  the codec. This is the encoding flyingrobots/wesley#985 decided and that
  Wesley's built-in emitter at `713a6cd0` generates; the parity test checks it
  on the schema that Wesley's own test of such arguments writes inline. A
  non-null argument whose default is `null` (`x: Int! = null`) still differs:
  the operation listing's `"defaultValue": null` reads as no default, so
  `wesley-rust` generates a required field with no presence tag where the
  built-in emitter generates an option.

### Removed

- The generic emitter no longer generates Weslaw validators or emits Weslaw
  provenance. Domain-specific targets own those behaviors.

## [0.1.0-alpha.1] - 2026-11-26

The first release from this repository publishes `wesley-rust-syntax` 0.1.0-alpha.1 to crates.io. `wesley-emit-rust` is not published from here: crates.io already has its 0.3.0-alpha.4 from flyingrobots/wesley, and its next release belongs to Wesley's major-version change (flyingrobots/wesley#882).

### Added

- A release workflow (`.github/workflows/release.yml`) run by an annotated `v*` tag on `main`. It checks the tag, the crate version and this changelog, runs formatting, clippy, the tests and `cargo publish --dry-run`, waits for approval in the `crates-io` environment, publishes `wesley-rust-syntax` only, checks that crates.io serves it and that a fresh crate can depend on it, and creates the GitHub release from this changelog. [RELEASING.md](RELEASING.md) describes the procedure.
- `scripts/check-package.sh`, run by CI and the release workflow, fails when the `wesley-rust-syntax` package lacks its README, `LICENSE` or `NOTICE`, when the crate's copies of `LICENSE` and `NOTICE` differ from the repository's, or when a workspace crate's path dependency on `wesley-rust-syntax` does not pin exactly its version.
- `wesley-emit-rust` (not published by this release): `crates/wesley-emit-rust`, Wesley's existing emitter, moved from flyingrobots/wesley at `bfff0f9a` (0.3.0-alpha.4) with its history and the fixtures its tests read. It depends on the published `wesley-core` and `wesley-emit-codec` 0.3.0-alpha.4 (flyingrobots/wesley#882).
- The repository, its license, and the rules for how the target generates code (flyingrobots/parley#116, flyingrobots/wesley#882).
- `crates/wesley-rust-syntax` 0.1.0-alpha.1 (Rust 1.71 or later), generic helpers for generating Rust with `syn`, `quote` and `prettyplease`: `naming::{type_name, field_name, variant_name, snake_case}`, `ident` (raw for `r#keyword`), `doc_attrs` and `inner_doc_attrs` (printed as `///` and `//!`), `print_file` (exactly one trailing newline) and `unique_names` (deterministic de-duplication). Its naming functions are `wesley-emit-rust`'s, moved rather than rewritten. Its tests compile a golden model with `rustc` offline against stand-ins for `serde` and `serde_json`, and fail if a string literal under its `src/` holds Rust syntax.

### Changed

- `wesley-emit-rust` is `publish = false` until flyingrobots/wesley#882 releases it, so this repository's release workflow can only publish `wesley-rust-syntax`. Its path dependency on `wesley-rust-syntax` also names `version = "=0.1.0-alpha.1"`, so a later publish of the emitter depends on the released crate.
- `wesley-emit-rust` (not published by this release): it takes its names from `wesley-rust-syntax`. Output is unchanged for every fixture; it differs only for names the old helpers got wrong or left non-idiomatic. A field named `self`, `super` or `crate` becomes `self_` (it was `r#self`, which is not a Rust token). Acronyms split as words (`userID` gives `user_id`, was `user_i_d`; `HTTPServer` gives `http_server`). A type name with an interior underscore is PascalCase (`foo_bar` gives `FooBar`, was `Foo_bar`). A variant mixing case and underscores keeps its humps (`camelCase_x` gives `CamelCaseX`, was `CamelcaseX`). Names that GraphQL cannot write (hyphens, a leading digit) follow the new crate's rules. Any renamed field keeps its wire name in `#[serde(rename)]`. Because type names are now PascalCase, `foo_bar` and `FooBar` normalise to the same name; the name table from #5 gives the later one `FooBar2`. The name table now uses `wesley_rust_syntax::unique_names`, the same algorithm, in place of the emitter's private copy.

### Fixed

- `wesley-emit-rust` (not published by this release): A `Float` field's LE-binary codec now compiles against its model (#3). The wire width stays **`f32`**: it is the shared codec plan's contract (`wesley-emit-codec` `ScalarKind::Float`), and flyingrobots/wesley-typescript's codecs write the same four bytes, so changing it here alone would split the two on the wire. The model stays **`f64`**, because GraphQL `Float` is double precision and the serde model must hold any JSON value the schema allows. The codec converts at the boundary, explicitly: the encoder writes `value as f32`, which rounds to the nearest `f32` (ties to even, out-of-range values to infinity), exactly as the TypeScript codec's `writeF32Le(number)` narrows a JavaScript number, and the decoder widens with `f64::from`, which is exact. Encoding is therefore lossy for an `f64` that has no exact `f32`, on both targets alike; a schema that needs full double precision on the wire needs a wider `ScalarKind` in the shared plan, which is a contract change for both targets, not a fix here.
- `wesley-emit-rust` (not published by this release): Recursive types compile (#4). A field or union member that holds a type by value is boxed (`Box<Node>`, `Option<Box<Node>>`, `Variant(Box<Member>)`) exactly when the held type can reach the holder again by value, that is, when both lie in the same strongly connected component of the by-value reference graph; a self reference is the one-type case. List references already have a `Vec` between them and are never boxed, and edges that are not on a cycle are left as they were, so acyclic schemas emit the same bytes as before. The answer depends only on the graph, so it is deterministic. The LE-binary decoders wrap those fields in `Box::new`; the wire is unchanged.
- `wesley-emit-rust` (not published by this release): Law validator function names are built from the plain snake_case stem, so a scalar or input whose name is a Rust keyword (`Gen`, `Type`) gives `validate_gen` and `validate_type_variant` instead of the invalid `validate_r#gen` and `validate_r#type_variant`, and validator names that normalise alike (`URL` and `Url`, `fooBar` and `foo_bar`) are made unique in law order like every other generated name (`validate_url`, `validate_url_2`).
- `wesley-emit-rust` (not published by this release): Names that normalise to the same Rust identifier no longer emit duplicate definitions (#5). The emitter **disambiguates** rather than refusing, because it returns source text and has no error channel. Within each scope (type names, including each operation's request and response; fields of one struct or request; variants of one enum or union; LE-binary codec function names) names are taken in source order: a name keeps its normalised form when that form is free, and a later name whose form is taken gets the first numeric suffix, counting from 2, that is neither taken nor the unsuffixed form of another name in the scope. The suffix is appended directly to a PascalCase name (`Thing2`, `FooBar2`) and after an underscore otherwise (`foo_bar_2`, `type_2` for a second `r#type`). Wire names are unchanged: a renamed field or variant keeps its source name in `#[serde(rename)]`. Models, codecs and law validators read one name table, so they agree. Schemas without collisions emit the same bytes as before.

[0.1.0-alpha.1]: https://github.com/flyingrobots/wesley-rust/releases/tag/v0.1.0-alpha.1
