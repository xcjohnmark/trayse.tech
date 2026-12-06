//! The hash manifest `templates/hashes.json` (task 1.3.6).
//!
//! Layout of the templates directory:
//!
//! ```text
//! templates/<template_id>/<version>.json        template specifications
//! templates/sources/<source_id>/<version>.json  source capability declarations (Proposed, R34)
//! templates/hashes.json                          id@version -> SHA-256 (hex)
//! ```
//!
//! A template directory is any top-level directory whose name contains a dot.
//! Hashes are [`trayse_commit::template_spec_hash`] and
//! [`trayse_commit::source_declaration_hash`]: plain SHA-256 of the RFC 8785
//! canonical bytes, so a file may be stored pretty-printed.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use trayse_commit::jcs::{self, Value};

use crate::hex;

/// Name of the manifest file inside the templates directory.
pub const MANIFEST_FILE: &str = "hashes.json";

/// Computed or recorded hashes, keyed by `id@version`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    /// Template specifications.
    pub templates: BTreeMap<String, String>,
    /// Source capability declarations.
    pub sources: BTreeMap<String, String>,
}

fn other(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn id_and_version(json: &[u8], id_key: &str) -> Option<(String, i64)> {
    let Ok(Value::Object(m)) = jcs::parse(json) else {
        return None;
    };
    let id = m
        .iter()
        .find(|(k, _)| k == id_key)
        .and_then(|(_, v)| match v {
            Value::String(s) => Some(s.clone()),
            _ => None,
        })?;
    let version = m
        .iter()
        .find(|(k, _)| k == "version")
        .and_then(|(_, v)| match v {
            Value::Number(x) if x.fract() == 0.0 && *x >= 1.0 && *x <= 65_535.0 => Some(*x as i64),
            _ => None,
        })?;
    Some((id, version))
}

fn scan(
    dir: &Path,
    id_key: &str,
    hash: fn(&[u8]) -> Result<trayse_commit::Digest, trayse_commit::Error>,
    out: &mut BTreeMap<String, String>,
) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_dir() || !name.contains('.') {
            continue;
        }
        let mut files: Vec<_> = fs::read_dir(entry.path())?.collect::<Result<_, _>>()?;
        files.sort_by_key(|e| e.file_name());
        for f in files {
            let fname = f.file_name().to_string_lossy().into_owned();
            let bytes = fs::read(f.path())?;
            let where_ = format!("{name}/{fname}");
            let digest = hash(&bytes).map_err(|e| other(format!("{where_}: {e}")))?;
            let (id, version) = id_and_version(&bytes, id_key)
                .ok_or_else(|| other(format!("{where_}: no {id_key} or version")))?;
            if id != name || fname != format!("{version}.json") {
                return Err(other(format!(
                    "{where_}: path does not match {id}@{version}"
                )));
            }
            out.insert(format!("{id}@{version}"), hex(&digest));
        }
    }
    Ok(())
}

/// Recompute every hash under `templates_dir`.
pub fn compute(templates_dir: &Path) -> io::Result<Manifest> {
    let mut m = Manifest::default();
    scan(
        templates_dir,
        "template_id",
        trayse_commit::template_spec_hash,
        &mut m.templates,
    )?;
    let sources = templates_dir.join("sources");
    if sources.is_dir() {
        scan(
            &sources,
            "source_id",
            trayse_commit::source_declaration_hash,
            &mut m.sources,
        )?;
    }
    Ok(m)
}

/// Read the recorded manifest `templates_dir/hashes.json`.
pub fn read(templates_dir: &Path) -> io::Result<Manifest> {
    let bytes = fs::read(templates_dir.join(MANIFEST_FILE))?;
    let bad = |m: &str| other(format!("{MANIFEST_FILE}: {m}"));
    let Value::Object(root) = jcs::parse(&bytes).map_err(|e| bad(&e.to_string()))? else {
        return Err(bad("not an object"));
    };
    let section = |key: &str| -> io::Result<BTreeMap<String, String>> {
        match root.iter().find(|(k, _)| k == key).map(|(_, v)| v) {
            None => Ok(BTreeMap::new()),
            Some(Value::Object(entries)) => entries
                .iter()
                .map(|(k, v)| match v {
                    Value::String(s) => Ok((k.clone(), s.clone())),
                    _ => Err(bad("hash is not a string")),
                })
                .collect(),
            Some(_) => Err(bad("section is not an object")),
        }
    };
    Ok(Manifest {
        templates: section("templates")?,
        sources: section("sources")?,
    })
}

/// Serialise a manifest (stable, sorted, pretty-printed).
pub fn to_json(m: &Manifest) -> String {
    fn section(out: &mut String, name: &str, entries: &BTreeMap<String, String>, last: bool) {
        out.push_str(&format!("  \"{name}\": {{\n"));
        let n = entries.len();
        for (i, (k, v)) in entries.iter().enumerate() {
            let comma = if i + 1 < n { "," } else { "" };
            out.push_str(&format!("    \"{k}\": \"{v}\"{comma}\n"));
        }
        out.push_str(if last { "  }\n" } else { "  },\n" });
    }
    let mut out = String::from("{\n");
    out.push_str("  \"algorithm\": \"sha256 of RFC 8785 canonical JSON (trayse_commit::template_spec_hash, source_declaration_hash)\",\n");
    out.push_str("  \"generated_by\": \"cargo run -p trayse-templates --bin trayse-template-hashes -- write templates\",\n");
    section(&mut out, "templates", &m.templates, false);
    section(&mut out, "sources", &m.sources, true);
    out.push_str("}\n");
    out
}

/// Compare recorded against computed hashes; returns one line per problem
/// (empty when they agree).
pub fn diff(recorded: &Manifest, computed: &Manifest) -> Vec<String> {
    let mut problems = Vec::new();
    for (kind, rec, comp) in [
        ("template", &recorded.templates, &computed.templates),
        ("source", &recorded.sources, &computed.sources),
    ] {
        for (k, v) in comp {
            match rec.get(k) {
                None => problems.push(format!(
                    "{kind} {k}: not recorded in {MANIFEST_FILE} (computed {v})"
                )),
                Some(r) if r != v => {
                    problems.push(format!("{kind} {k}: MISMATCH recorded {r}, computed {v}"))
                }
                Some(_) => {}
            }
        }
        for k in rec.keys() {
            if !comp.contains_key(k) {
                problems.push(format!("{kind} {k}: recorded but no file found"));
            }
        }
    }
    problems
}

/// Recompute and compare with the recorded manifest.
pub fn check(templates_dir: &Path) -> io::Result<Vec<String>> {
    Ok(diff(&read(templates_dir)?, &compute(templates_dir)?))
}
