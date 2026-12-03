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
The CLI rejects LE-binary output for operation arguments that are non-null
and have a default. The shared codec plan needs a wire representation for
omission. See [Wesley #985](https://github.com/flyingrobots/wesley/issues/985).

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

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
