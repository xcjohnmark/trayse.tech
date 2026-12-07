//! Reads the committed IDLs (`idls/*.json`) to check interface properties:
//! which instructions accept which argument fields. INV-2, INV-3, INV-5 and
//! INV-13 use it for "no instruction exists that accepts new values for
//! these fields".

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// `idls/trayse_resolution.json`.
pub const RESOLUTION_IDL: &str = include_str!("../../../idls/trayse_resolution.json");
/// `idls/trayse_markets.json`.
pub const MARKETS_IDL: &str = include_str!("../../../idls/trayse_markets.json");

/// For every instruction, the names of every argument field it accepts,
/// recursively through defined struct and enum types (`args.price.feed_id`
/// contributes `price` and `feed_id`).
pub fn instruction_fields(idl: &str) -> BTreeMap<String, BTreeSet<String>> {
    let v: Value = serde_json::from_str(idl).expect("idl json");
    let types: BTreeMap<String, Value> = v["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["name"].as_str().unwrap().to_string(), t["type"].clone()))
        .collect();
    let mut out = BTreeMap::new();
    for ix in v["instructions"].as_array().unwrap() {
        let mut fields = BTreeSet::new();
        for arg in ix["args"].as_array().unwrap() {
            fields.insert(
                arg["name"]
                    .as_str()
                    .unwrap()
                    .trim_start_matches('_')
                    .to_string(),
            );
            collect(&arg["type"], &types, &mut fields, 0);
        }
        out.insert(ix["name"].as_str().unwrap().to_string(), fields);
    }
    out
}

fn collect(ty: &Value, types: &BTreeMap<String, Value>, out: &mut BTreeSet<String>, depth: usize) {
    assert!(depth < 16, "type nesting too deep");
    if let Some(name) = ty
        .get("defined")
        .and_then(|d| d.get("name"))
        .and_then(Value::as_str)
    {
        if let Some(def) = types.get(name) {
            collect_def(def, types, out, depth + 1);
        }
    } else if let Some(inner) = ty.get("array").and_then(|a| a.get(0)) {
        collect(inner, types, out, depth + 1);
    } else if let Some(inner) = ty.get("vec").or_else(|| ty.get("option")) {
        collect(inner, types, out, depth + 1);
    }
}

fn collect_def(
    def: &Value,
    types: &BTreeMap<String, Value>,
    out: &mut BTreeSet<String>,
    depth: usize,
) {
    if let Some(fields) = def.get("fields").and_then(Value::as_array) {
        for f in fields {
            if let Some(n) = f.get("name").and_then(Value::as_str) {
                out.insert(n.to_string());
                collect(&f["type"], types, out, depth);
            } else {
                collect(f, types, out, depth);
            }
        }
    }
    if let Some(variants) = def.get("variants").and_then(Value::as_array) {
        for var in variants {
            collect_def(var, types, out, depth);
        }
    }
}

/// Instructions of `idl` that accept any field in `names`.
pub fn instructions_accepting(idl: &str, names: &[&str]) -> BTreeSet<String> {
    instruction_fields(idl)
        .into_iter()
        .filter(|(_, fields)| names.iter().any(|n| fields.contains(*n)))
        .map(|(ix, _)| ix)
        .collect()
}
