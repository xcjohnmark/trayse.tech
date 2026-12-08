//! `trayse-signer`: the outcome signing service (phase 3.4.5).
//!
//! Reads one base64 transaction message on standard input, applies
//! [`trayse_resolver::signer`]'s policy and ledger, and prints the base64
//! signature. It signs nothing but exactly one `post_outcome`.
//! `trayse-signer --pubkey` prints the key's address.
//!
//!   RESOLVER_KEYPAIR   key file (default ~/.config/solana/trayse/resolver.json;
//!                      the standby is ~/.config/solana/trayse/standby.json)
//!   SIGNER_LEDGER      ledger file (default ~/.config/solana/trayse/signer-ledger.json)
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use base64::Engine;
use trayse_resolver::{arweave, config, signer};

fn home(rel: &str) -> String {
    format!("{}/{rel}", std::env::var("HOME").unwrap_or_default())
}

fn run() -> Result<String, String> {
    let key_path = config::var("RESOLVER_KEYPAIR")
        .unwrap_or_else(|| home(".config/solana/trayse/resolver.json"));
    let ledger_path = PathBuf::from(
        config::var("SIGNER_LEDGER")
            .unwrap_or_else(|| home(".config/solana/trayse/signer-ledger.json")),
    );
    let key = arweave::load_key(&key_path)?;
    if std::env::args().nth(1).as_deref() == Some("--pubkey") {
        return Ok(bs58::encode(key.verifying_key().as_bytes()).into_string());
    }
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let message = base64::engine::general_purpose::STANDARD
        .decode(input.trim())
        .map_err(|e| format!("message: {e}"))?;
    let mut ledger = signer::Ledger::load(&ledger_path)?;
    let sig = signer::sign(&key, &mut ledger, &message)?;
    ledger.save(&ledger_path)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(sig))
}

fn main() -> ExitCode {
    match run() {
        Ok(sig) => {
            println!("{sig}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("refused: {e}");
            ExitCode::FAILURE
        }
    }
}
