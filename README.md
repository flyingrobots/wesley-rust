# wesley-rust

A [Wesley](https://github.com/flyingrobots/wesley) target that emits Rust: models with serde, operation bindings, and little-endian binary codecs.

Wesley compiles GraphQL SDL into an intermediate representation (IR). This
target reads that IR as a standalone program. It generates Rust models without
interpreting schema directives. Projects such as
[wesley-parley](https://github.com/flyingrobots/wesley-parley) can also use the
Rust syntax library directly. See [the emitter migration](https://github.com/flyingrobots/wesley/issues/882).

## Generate Rust models

Build the target from this checkout, then pass it IR from Wesley
0.4.0-alpha.2.

```sh
cargo build --locked --bin wesley-rust
wesley schema lower --schema schema.graphql --json --human |
  target/debug/wesley-rust --human
```

Pass an IR file as a positional argument to read from disk. The default output
is one JSON Lines record containing the generated source. Use `--human` to
write Rust source directly. Machine `--help` includes the schemas for the
records the CLI emits. Use `--schema` to print the schemas on their own.

For request structs and response aliases, save the operation listing from the
same schema and pass it with `--operations`. This supplies the names of custom
query, mutation and subscription roots.

```sh
wesley schema lower --schema schema.graphql --json --human > schema.ir.json
wesley schema operations --schema schema.graphql --json --human > schema.operations.json
target/debug/wesley-rust --human --operations schema.operations.json schema.ir.json > models.rs
target/debug/wesley-rust --human --le-binary --operations schema.operations.json schema.ir.json > codecs.rs
```

Include the codecs in a module that can see the generated models. The codec
runtime must provide `CodecError`, `Reader` and `Writer` in `crate::codec`.
An operation argument that has a default is optional on the wire even when it
is non-null (`limit: Int! = 10`): the codec writes `0x00` when it is omitted,
or `0x01` and the value, as for a nullable argument. The default value is not
part of the codec. See [Wesley #985](https://github.com/flyingrobots/wesley/issues/985).
A non-null argument whose default is `null` (`x: Int! = null`) is the
exception. Wesley's operation listing records that default as
`"defaultValue": null`, which `wesley-rust` reads as no default, so it
generates a required field (`i32`) with no presence tag where Wesley's
built-in emitter generates an option.

## Generate Rust models in a browser

The unpublished `wesley-rust-web` package exposes `emitRust(irJson)` to browser JavaScript. It takes Wesley L1 IR as JSON text and returns the same model declarations as `wesley-rust --human`. Malformed IR or an unsupported wire version throws a JavaScript error.

With Rust 1.100.1, the `wasm32-unknown-unknown` target, and `wasm-bindgen` CLI 0.2.130, build the package and generate its browser module.

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p wesley-rust-web
wasm-bindgen --target web --out-dir browser-bindings target/wasm32-unknown-unknown/release/wesley_rust_web.wasm
```

_Listing 1. Build the Wasm library and generate the JavaScript module for native browser imports._

Serve the generated JavaScript module and Wasm file together. Import the default initializer and `emitRust` from `wesley_rust_web.js`, await the initializer, then call `emitRust` with the serialized IR.

## Status

`crates/wesley-emit-rust` comes from Wesley 0.3.0-alpha.4 at `bfff0f9a`. The
models, library operation bindings and little-endian binary codecs are built
with `syn` and formatted by `prettyplease`. See
[issue #1](https://github.com/flyingrobots/wesley-rust/issues/1) for the
external target migration.

`crates/wesley-rust-syntax` is the generic Rust syntax tooling that this emitter and other generating programs (such as wesley-parley) build on: naming (`type_name`, `field_name`, `variant_name`), raw-aware identifiers, `///` and `//!` doc attributes, `print_file` over `prettyplease`, and deterministic name de-duplication. It understands no schema and builds no code from strings. The emitter already takes its names from it. See [its README](crates/wesley-rust-syntax/README.md).

`wesley-rust-syntax` is the one crate this repository publishes to crates.io; `wesley-emit-rust` stays `publish = false` until flyingrobots/wesley#882 releases it. [RELEASING.md](RELEASING.md) describes how a release is tagged, approved and verified.

## How it generates code

The migration applies the following rules to generated Rust.

| Concern | Choice |
| --- | --- |
| Written in | Rust (stable) |
| Syntax tree | `syn` |
| Printer | `prettyplease` over `syn::File` (built with `quote`) |
| Checked by | `cargo check` and `cargo clippy` on every golden crate |

Rules every change keeps:

- **No code as strings.** A generated identifier, literal or comment enters the output as a node of the tree, never by concatenating source text. Escaping is the printer's job.
- **Golden output is checked by the real toolchain.** Every golden file is compiled or type-checked in CI by the toolchain named above, not only compared byte for byte.
- **Deterministic to the byte.** The same IR and options give the same bytes on every machine. CI runs the generator twice and compares.
- **The IR is the only input.** The target reads the published IR (flyingrobots/wesley#881) and never depends on Wesley's internals.

## Parity with Wesley's built-in emitters

`wesley-rust` replaces the Rust emitters built into Wesley (`wesley emit rust` and `wesley emit le-binary-rust`), so a test compares the two on every GraphQL file in Wesley's repository. The built-in emitters are a dev-dependency pinned to one Wesley commit in [the emitter's manifest](crates/wesley-emit-rust/Cargo.toml), and the test reads the GraphQL files from the checkout Cargo fetched for that commit. For each file it lowers the schema with Wesley's own `wesley-core`, generates models and codecs with the built-in library, runs the `wesley-rust` program on the same IR and operation listing, and writes one line for each output. The whole report must equal [the reviewed report](crates/wesley-emit-rust/tests/builtin_parity/expected.txt).

```sh
cargo test --locked --test builtin_parity
```

_Listing 2. Run the parity check. It needs no Wesley checkout of your own; when the report changes, the failure prints the report lines that differ by position and names a file under `target/tmp` that holds the new report._

Select the test with `--test`, as Listing 2 does: the pinned Wesley has a package that is also named `wesley-emit-rust`, so Cargo refuses `-p wesley-emit-rust` in this workspace as ambiguous. Each line of the report is one of the results in Table 1.

| Report line | Meaning |
| --- | --- |
| `identical bytes` | The two emitters wrote the same file. |
| `same syntax, different layout` | The files parse to the same Rust. They differ only in what a printer chooses: indentation, line breaks, blank lines, trailing commas, and braces around a one-expression `match` arm or closure body. |
| `accepted: ...` | The files differ only by the accepted differences in Table 2, which the line names. |
| `does not lower: no emitter runs` | Wesley rejects the schema, so neither emitter has an IR to read. |
| `DIFFERENT: ...` | Anything else, with the reason: the first line of the printed syntax that differs, or that an output does not parse, that `wesley-rust` refuses the input, that comment lines differ, or that a rename is not one-to-one. No reviewed report contains this line. |

_Table 1. Results in the parity report. Only the first four are accepted. The test also fails when the reviewed report itself holds any other result, or an `accepted:` line that names nothing, so replacing `expected.txt` cannot accept a `DIFFERENT` line._

The test accepts a difference only when a rule in Table 2 explains it. It applies each rule to the built-in output's syntax tree, prints both trees with `prettyplease`, and requires the printed text to be equal. Comments are not part of a syntax tree, so the test compares comment lines separately.

| Name in the report | Built-in output | `wesley-rust` output | Why it is accepted |
| --- | --- | --- | --- |
| `direct-encoder` | `writer.write_option(&value.at, \|writer, x\| enc_date(writer, x))` | `writer.write_option(&value.at, enc_date)` | The closure only forwards its arguments, so the call is the same. The bytes written do not change. |
| `float-boundary` | `writer.write_f32_le(value.ratio)` and `reader.read_f32_le()?` | `writer.write_f32_le(value.ratio as f32)` and `reader.read_f32_le().map(f64::from)?` | Models hold a GraphQL `Float` as `f64` and the wire holds `f32`, so the built-in codec does not compile against its own model ([issue 3](https://github.com/flyingrobots/wesley-rust/issues/3)). The wire stays four bytes. |
| `scalar-codec-names` | `enc_u_u_i_d`, `dec_u_u_i_d` | `enc_uuid`, `dec_uuid` | Names come from `wesley-rust-syntax`, which keeps an acronym as one word. These functions are called but not generated, by either emitter ([Wesley issue 1034](https://github.com/flyingrobots/wesley/issues/1034)), so code that supplies them must use the new names. |
| `renamed A -> B` | `QuerycliRequest`, `encode_querycli_request` | `QueryCliRequest`, `encode_query_cli_request` | The same naming rules start a new word at an underscore, here for the field `_cli`. Every use of the name changes with its declaration, and codecs follow the renames of their models. In the reviewed report the renames are operation type names and codec function names only, so no name on the wire changes. Code of your own that uses the old names must change. |
| `model-renames` | `QuerycliRequest`, used in a codec | `QueryCliRequest` | A codec uses the type names its models declare, so it follows the renames on the models line of the same file. The codecs line does not repeat them. |

_Table 2. Accepted differences from the built-in emitters. In the reviewed report at the pinned commit, none changes what is serialized. `scalar-codec-names` and `renamed` change names that your own code may use._

The comparer pairs declared names by position and accepts any one-to-one renaming of them. It does not check that a rename leaves the wire unchanged: a reordered pair of fields or variants, a field renamed without `#[serde(rename)]`, or a name renamed onto one the file already calls would also print as `renamed`. Nor does it check the renames a codec takes from its models against the names the codec declares. The report lists every rename, so read each one before you accept a new report.

The check has four limits. It covers the generated source, not Wesley's `--metadata-out` sidecar or its `--codec-import` option, which `wesley-rust` does not have. It covers the `.graphql` files in Wesley's repository, not the schemas that Wesley's Rust tests write inline or build as IR in code, with one exception. No `.graphql` file has an operation argument that is non-null with a default, so a second test compares the two emitters on the schema that Wesley's own test of such arguments writes inline (`limit: Int! = 10` and `sort: SortOrder! = ASC`, from `crates/wesley-bin/tests/le_binary_defaulted_args.rs`). Its models differ only in layout and its codecs by `direct-encoder` ([issue 17](https://github.com/flyingrobots/wesley-rust/issues/17)). It does not reach every construct on which the two emitters are known to differ. The reviewed report shows none of these, for example: a type that holds itself by value (`wesley-rust` boxes it), names that normalise alike (`wesley-rust` adds a numeric suffix), a field named `self`, `super` or `crate` (the built-in output does not parse), or a camel-case acronym field (`userID` is `user_i_d` in built-in output and `user_id` here). The changelog entries for 0.1.0-alpha.1 describe these and others. And it describes the pinned commit only.

Some of the 47 files exercise little. Wesley rejects 11 as single files, and the two of those under `composition/` were not tried as a composed schema. Four files that lower are operation documents with no types, and `schemas/directives.graphql` declares one scalar and no other type, so their codec output is the fixed runtime only.

To compare against a newer Wesley, change the `rev` of both pinned dependencies and run the test once without `--locked`, so that Cargo updates `Cargo.lock`. If the report changed, the test fails and prints the report lines that differ by position. After a file is added or removed, the later lines are compared out of step, so compare the whole new report under `target/tmp` with `expected.txt` instead. Read every changed line, and replace `expected.txt` only when you accept them all. Then recheck what this section and the changelog say about the report: the pinned commit, the counts of files and results, the examples in Table 2, and each sentence about "the reviewed report". Never accept a report that contains `DIFFERENT`, and the test fails if `expected.txt` holds one: that line means the emitters disagree in a way no rule explains, so fix the emitter or add a reviewed rule with a test.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
