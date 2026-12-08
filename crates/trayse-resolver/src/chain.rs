//! Solana JSON-RPC and the `post_outcome` transaction (phase 3.4.5).
//!
//! The worker builds the message here, the signing service signs it, and
//! the worker sends it. Nothing here holds a key.

use std::str::FromStr;
use std::time::Duration;

use anchor_lang::prelude::Pubkey;
use base64::Engine;
use serde_json::{json, Value};
use trayse_client::trayse_resolution as res;

use crate::evidence::PostedResult;

/// A JSON-RPC endpoint. The URL may carry an API key: it is never printed.
pub struct Rpc {
    pub url: String,
}

impl Rpc {
    fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let resp: Value = ureq::post(&self.url)
            .timeout(Duration::from_secs(30))
            .send_json(body)
            .map_err(|e| format!("rpc {method}: {}", redact(&e.to_string())))?
            .into_json()
            .map_err(|e| format!("rpc {method}: {e}"))?;
        if let Some(err) = resp.get("error") {
            return Err(format!("rpc {method}: {err}"));
        }
        Ok(resp["result"].clone())
    }

    pub fn latest_blockhash(&self) -> Result<[u8; 32], String> {
        let v = self.call("getLatestBlockhash", json!([{ "commitment": "confirmed" }]))?;
        let s = v["value"]["blockhash"].as_str().ok_or("no blockhash")?;
        decode32(s)
    }

    /// Account data, or `None` if the account does not exist.
    pub fn account(&self, address: &Pubkey) -> Result<Option<Vec<u8>>, String> {
        let v = self.call(
            "getAccountInfo",
            json!([address.to_string(), { "encoding": "base64", "commitment": "confirmed" }]),
        )?;
        if v["value"].is_null() {
            return Ok(None);
        }
        let b64 = v["value"]["data"][0].as_str().ok_or("no account data")?;
        base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    /// Every account of `program` whose data starts with `discriminator`,
    /// as (address, data).
    pub fn program_accounts(
        &self,
        program: &Pubkey,
        discriminator: &[u8; 8],
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        let v = self.call(
            "getProgramAccounts",
            json!([program.to_string(), { "encoding": "base64", "commitment": "confirmed",
                "filters": [{ "memcmp": { "offset": 0, "bytes": bs58::encode(discriminator).into_string() } }] }]),
        )?;
        let mut out = Vec::new();
        for a in v.as_array().ok_or("no account list")? {
            let address = a["pubkey"].as_str().ok_or("no pubkey")?.to_string();
            let b64 = a["account"]["data"][0].as_str().ok_or("no data")?;
            let data = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| e.to_string())?;
            out.push((address, data));
        }
        Ok(out)
    }

    /// Sends a signed transaction (preflight on) and returns its signature.
    pub fn send(&self, tx: &[u8]) -> Result<String, String> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(tx);
        let v = self.call(
            "sendTransaction",
            json!([b64, { "encoding": "base64", "preflightCommitment": "confirmed" }]),
        )?;
        v.as_str().map(String::from).ok_or("no signature".into())
    }

    /// Simulates a transaction without checking signatures, with a fresh
    /// blockhash; returns the error (null on success) and the logs.
    pub fn simulate(&self, tx: &[u8]) -> Result<Value, String> {
        let b64 = base64::engine::general_purpose::STANDARD.encode(tx);
        let v = self.call(
            "simulateTransaction",
            json!([b64, { "encoding": "base64", "sigVerify": false,
                "replaceRecentBlockhash": true, "commitment": "confirmed" }]),
        )?;
        Ok(json!({ "err": v["value"]["err"], "logs": v["value"]["logs"] }))
    }

    /// Waits for `confirmed`; errors if the transaction failed.
    pub fn confirm(&self, signature: &str, timeout: Duration) -> Result<(), String> {
        let start = std::time::Instant::now();
        while start.elapsed() < timeout {
            let v = self.call(
                "getSignatureStatuses",
                json!([[signature], { "searchTransactionHistory": false }]),
            )?;
            let s = &v["value"][0];
            if !s.is_null() {
                if !s["err"].is_null() {
                    return Err(format!("transaction failed: {}", s["err"]));
                }
                let c = s["confirmationStatus"].as_str().unwrap_or_default();
                if c == "confirmed" || c == "finalized" {
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        Err("not confirmed in time".into())
    }
}

/// Hides an `api-key=` query value.
pub fn redact(s: &str) -> String {
    match s.find("api-key=") {
        Some(i) => {
            let rest = &s[i + 8..];
            let end = rest.find(['&', '"', ' ', ')']).unwrap_or(rest.len());
            format!("{}api-key=REDACTED{}", &s[..i], &rest[end..])
        }
        None => s.to_string(),
    }
}

pub fn decode32(s: &str) -> Result<[u8; 32], String> {
    let v = bs58::decode(s).into_vec().map_err(|e| e.to_string())?;
    v.try_into().map_err(|_| "not 32 bytes".to_string())
}

pub fn pubkey(s: &str) -> Result<Pubkey, String> {
    Pubkey::from_str(s).map_err(|e| format!("{s}: {e}"))
}

/// The template id as the program stores it (48 bytes, zero-padded).
pub fn padded_template_id(id: &str) -> Result<[u8; 48], String> {
    let mut out = [0u8; 48];
    let b = id.as_bytes();
    if b.len() > 48 {
        return Err("template id longer than 48 bytes".into());
    }
    out[..b.len()].copy_from_slice(b);
    Ok(out)
}

/// The Resolution record, decoded.
pub fn record(rpc: &Rpc, resolution: &Pubkey) -> Result<res::accounts::Resolution, String> {
    let data = rpc
        .account(resolution)?
        .ok_or_else(|| format!("no Resolution record at {resolution}"))?;
    trayse_client::decode::<res::accounts::Resolution>(&data).map_err(|e| e.to_string())
}

/// The unsigned legacy message for one `post_outcome`.
pub fn post_outcome_message(
    resolver_authority: &Pubkey,
    resolution: &Pubkey,
    template_id: &str,
    template_version: u16,
    result: PostedResult,
    evidence_hash: [u8; 32],
    blockhash: [u8; 32],
) -> Result<Vec<u8>, String> {
    let id = padded_template_id(template_id)?;
    let ix = trayse_client::instruction(
        res::ID,
        res::client::accounts::PostOutcome {
            resolver_authority: *resolver_authority,
            resolver: trayse_client::pda::resolver(resolver_authority),
            resolution: *resolution,
            template: trayse_client::pda::template(&id, template_version),
            event_authority: trayse_client::pda::event_authority(&res::ID),
            program: res::ID,
        },
        res::client::args::PostOutcome {
            _args: res::types::PostOutcomeArgs {
                template_id: id,
                template_version,
                result: match result {
                    PostedResult::Outcome { index } => res::types::PostedResult::Outcome { index },
                    PostedResult::Void { reason } => res::types::PostedResult::Void { reason },
                },
                evidence_hash,
            },
        },
    );
    let hash = solana_hash::Hash::new_from_array(blockhash);
    let msg = solana_message::Message::new_with_blockhash(&[ix], Some(resolver_authority), &hash);
    Ok(msg.serialize())
}

/// A wire transaction from a message and its one signature.
pub fn transaction(message: &[u8], signature: &[u8; 64]) -> Vec<u8> {
    let mut tx = Vec::with_capacity(1 + 64 + message.len());
    tx.push(1); // compact-u16 signature count
    tx.extend_from_slice(signature);
    tx.extend_from_slice(message);
    tx
}
