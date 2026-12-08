//! Secrets and settings from the environment, falling back to the nearest
//! `.env.local` up the directory tree. Values are never printed.

use std::path::PathBuf;

/// The nearest `.env.local` at or above the working directory.
fn env_file() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let f = dir.join(".env.local");
        if f.is_file() {
            return Some(f);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// `name` from the environment, else from `.env.local`.
pub fn var(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        if !v.is_empty() {
            return Some(v);
        }
    }
    let text = std::fs::read_to_string(env_file()?).ok()?;
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == name).then(|| v.trim().trim_matches('"').to_string())
    })
}

/// Like [`var`], but an error naming the missing variable.
pub fn require(name: &str) -> Result<String, String> {
    var(name).ok_or_else(|| format!("{name} is not set (environment or .env.local)"))
}
