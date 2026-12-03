//! JavaScript binding for the standalone Rust model emitter.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

/// Emits Rust model declarations using a serialized Wesley L1 IR document.
///
/// # Errors
/// Returns a JavaScript error if the IR cannot be read or its version is unsupported.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = emitRust)]
pub fn emit_rust(_ir_json: &str) -> Result<String, JsError> {
    Err(JsError::new(
        "browser Rust model emission is not implemented",
    ))
}
