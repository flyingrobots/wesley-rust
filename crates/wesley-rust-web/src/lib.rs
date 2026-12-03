//! JavaScript binding for the standalone Rust model emitter.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::{JsError, wasm_bindgen};
#[cfg(target_arch = "wasm32")]
use wesley_ir::WesleyIR;

/// Emits Rust model declarations using a serialized Wesley L1 IR document.
///
/// # Errors
/// Returns a JavaScript error if the IR cannot be read or its version is unsupported.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = emitRust)]
pub fn emit_rust(ir_json: &str) -> Result<String, JsError> {
    let ir: WesleyIR = serde_json::from_str(ir_json)
        .map_err(|error| JsError::new(&format!("Invalid Wesley IR: {error}")))?;
    ir.ensure_supported_version()
        .map_err(|error| JsError::new(&error.to_string()))?;
    Ok(wesley_emit_rust::emit_rust(&ir))
}
