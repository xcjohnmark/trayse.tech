//! Recompute template and source declaration hashes (task 1.3.6).
//!
//! ```text
//! trayse-template-hashes check [templates_dir]   exit 1 on any mismatch
//! trayse-template-hashes write [templates_dir]   rewrite templates_dir/hashes.json
//! ```
//!
//! `templates_dir` defaults to `templates`.

use std::path::PathBuf;
use std::process::ExitCode;

use trayse_templates::manifest;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, dir) = match args.as_slice() {
        [cmd] => (cmd.as_str(), PathBuf::from("templates")),
        [cmd, dir] => (cmd.as_str(), PathBuf::from(dir)),
        _ => {
            eprintln!("usage: trayse-template-hashes <check|write> [templates_dir]");
            return ExitCode::from(2);
        }
    };
    let computed = match manifest::compute(&dir) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match cmd {
        "write" => {
            let path = dir.join(manifest::MANIFEST_FILE);
            if let Err(e) = std::fs::write(&path, manifest::to_json(&computed)) {
                eprintln!("error: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
            println!("wrote {}", path.display());
            ExitCode::SUCCESS
        }
        "check" => {
            let recorded = match manifest::read(&dir) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let problems = manifest::diff(&recorded, &computed);
            for (k, v) in computed.templates.iter().chain(computed.sources.iter()) {
                let bad = problems.iter().any(|p| p.contains(&format!(" {k}:")));
                println!("{} {k} {v}", if bad { "FAIL" } else { "ok  " });
            }
            for p in &problems {
                eprintln!("{p}");
            }
            if problems.is_empty() {
                println!(
                    "all hashes match {}",
                    dir.join(manifest::MANIFEST_FILE).display()
                );
                ExitCode::SUCCESS
            } else {
                eprintln!("{} problem(s)", problems.len());
                ExitCode::FAILURE
            }
        }
        _ => {
            eprintln!("unknown command {cmd}; expected check or write");
            ExitCode::from(2)
        }
    }
}
