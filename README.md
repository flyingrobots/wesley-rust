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
write Rust source directly or `--schema` to inspect the output schema.

## Status

`crates/wesley-emit-rust` comes from Wesley 0.3.0-alpha.4 at `bfff0f9a`. The
models and library operation bindings are built with `syn` and formatted by
`prettyplease`. [Issue #1](https://github.com/flyingrobots/wesley-rust/issues/1)
also tracks converting the little-endian binary codec generator to syntax trees.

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
