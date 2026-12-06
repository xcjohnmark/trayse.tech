//! Emit native rendering results for the WebAssembly cross-check.
//!
//! Usage: cargo run -p trayse-templates --example render_vectors -- <out.json>
//! Writes `[{"name":..,"output_hex":..} | {"name":..,"error":..}]` for the
//! vectors in tests/vectors/render.json, using the files under templates/.

#[path = "../tests/common.rs"]
mod common;

use trayse_commit::jcs::Value;
use trayse_templates::{hex, render_to_canonical_json};

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: render_vectors <out.json>");
    let items = common::vectors()
        .into_iter()
        .map(|v| {
            let spec = common::read_template(&v.template);
            let result = match render_to_canonical_json(
                &spec,
                v.params_json.as_bytes(),
                v.derived_json.as_bytes(),
            ) {
                Ok(bytes) => ("output_hex".to_string(), Value::String(hex(&bytes))),
                Err(e) => ("error".to_string(), Value::String(e.to_string())),
            };
            Value::Object(vec![("name".into(), Value::String(v.name)), result])
        })
        .collect();
    std::fs::write(&out, Value::Array(items).to_canonical().unwrap()).unwrap();
    println!("wrote {out}");
}
