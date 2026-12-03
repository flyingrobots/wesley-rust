# wesley-emit-codec

Use this crate to plan the wire layout for Wesley’s little-endian binary codecs. The plan describes scalar values, named types, optional values, lists, and operation variables. A backend uses it to render source in its own language.

Use Rust 1.88 or newer and a checkout of this repository named `wesley-rust`. From its parent directory, run `cargo new wesley-example` and `cd wesley-example`. Add the published compiler and the workspace planner, then save Listing 2 as `src/main.rs`.

```bash
cargo add wesley-core@=0.4.0-alpha.2 --no-default-features
cargo add --path ../wesley-rust/crates/wesley-emit-codec
```

_Listing 1. The compiler supplies the IR and root operations expected by the local planner._

The example plans one data type and one root operation. Run it with `cargo run`.

```rust
fn main() -> Result<(), wesley_core::WesleyError> {
    let sdl = "type Product { id: ID! } type Query { product(id: ID!): Product }";
    let ir = wesley_core::lower_schema_sdl(sdl)?;
    let operations = wesley_core::list_schema_operations_sdl(sdl)?;
    let plan = wesley_emit_codec::plan(&ir, &operations);
    assert_eq!(plan.len(), 2);
    Ok(())
}
```

_Listing 2. The Product fields and the product query’s arguments get separate codec definitions._

The returned `Vec<CodecDef>` retains GraphQL source names and field order. The standalone Rust emitter renders the plan into encoders and decoders. The implementation came from [Wesley](https://github.com/flyingrobots/wesley/tree/dcd0d0480de6f1ecbda39a0d021f5c4f6d56e7d2/crates/wesley-emit-codec) and remains unpublished from this repository.

Wesley is pre-1.0. Pin an exact version for release dependencies. Apache-2.0.
