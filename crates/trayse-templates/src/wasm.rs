//! WebAssembly bindings (wasm-bindgen). Inputs are UTF-8 bytes
//! (`Uint8Array`), as in `trayse-commit-wasm`, so a JavaScript string with an
//! unpaired surrogate cannot be silently repaired before parsing.

use wasm_bindgen::prelude::*;

/// Render a question from the specification, the creator's parameters and the
/// provider-derived values (filled by the backend from the data source; `{}`
/// when the template has none). The renderer cannot verify provider-derived
/// values. Returns the RFC 8785 canonical JSON bytes of
/// `{"outcomes":[...],"question":"...","template":"id@v","template_hash":"<hex>"}`,
/// byte-identical to [`crate::render_to_canonical_json`] natively.
#[wasm_bindgen(js_name = renderQuestion)]
pub fn render_question(
    spec_json: &[u8],
    params_json: &[u8],
    derived_json: &[u8],
) -> Result<Vec<u8>, JsError> {
    crate::render_to_canonical_json(spec_json, params_json, derived_json)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// The rendering rules this build implements.
#[wasm_bindgen(js_name = rendererVersion)]
pub fn renderer_version() -> String {
    crate::RENDERER_V1.to_string()
}
