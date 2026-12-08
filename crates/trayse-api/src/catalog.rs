//! The template catalogue: every frozen specification under `templates/`
//! with its hash from `templates/hashes.json` and its on-chain address.
//! The hash is recomputed at load; a mismatch refuses to start.

use std::path::Path;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Template {
    pub id: String,
    pub version: u16,
    pub name: String,
    pub category: String,
    pub market_type: String,
    /// `resolver_behaviour.mode`.
    pub mode: String,
    /// `resolver_behaviour.registration`.
    pub registration: String,
    pub spec: Value,
    pub spec_bytes: Vec<u8>,
    pub spec_sha256: String,
    /// The Template account (PDA).
    pub address: String,
}

impl Template {
    pub fn key(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
    pub fn needs_approval(&self) -> bool {
        self.registration != "permissionless"
    }
    pub fn outcome_count(&self) -> usize {
        self.spec["outcomes"].as_array().map_or(0, Vec::len)
    }
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

pub fn padded_id(id: &str) -> [u8; 48] {
    let mut out = [0u8; 48];
    out[..id.len().min(48)].copy_from_slice(&id.as_bytes()[..id.len().min(48)]);
    out
}

/// Loads `<dir>/<id>/<version>.json` for every entry in `<dir>/hashes.json`.
pub fn load(dir: &Path) -> Result<Vec<Template>, String> {
    let hashes: Value = serde_json::from_slice(
        &std::fs::read(dir.join("hashes.json")).map_err(|e| format!("hashes.json: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (key, hash) in hashes["templates"].as_object().ok_or("no templates")? {
        let (id, version) = key.rsplit_once('@').ok_or("bad key")?;
        let version: u16 = version.parse().map_err(|_| "bad version")?;
        let path = dir.join(id).join(format!("{version}.json"));
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let computed = trayse_resolver::providers::hex(
            &trayse_commit::template_spec_hash(&bytes).map_err(|e| format!("{e:?}"))?,
        );
        if Some(computed.as_str()) != hash.as_str() {
            return Err(format!(
                "{key}: specification hash differs from hashes.json"
            ));
        }
        let spec: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        out.push(Template {
            id: id.into(),
            version,
            name: s(&spec, "name"),
            category: s(&spec, "category"),
            market_type: s(&spec, "market_type"),
            mode: s(&spec["resolver_behaviour"], "mode"),
            registration: s(&spec["resolver_behaviour"], "registration"),
            spec,
            spec_bytes: bytes,
            spec_sha256: computed,
            address: trayse_client::pda::template(&padded_id(id), version).to_string(),
        });
    }
    out.sort_by_key(Template::key);
    Ok(out)
}
