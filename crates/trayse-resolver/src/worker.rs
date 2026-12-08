//! The resolver worker for one registration (phases 3.4.3–3.4.7, Flow 13).
//!
//! [`step`] does one pass: check the on-chain record, run the job, save it
//! to the queue, and once there is a result to post, build and store the
//! evidence bundle and post it through the signing service. It returns
//! when the job next needs attention, so a runner can sleep until then or
//! a scheduler can call it again.
//!
//! Before anything else the worker recomputes the parameter commitment
//! from the parameters it was given and compares it with the record's: it
//! never resolves on parameters the record does not commit to.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use base64::Engine;
use serde::Deserialize;
use trayse_client::trayse_resolution::types::ResolutionState;

use crate::chain::{self, Rpc};
use crate::db::Db;
use crate::evidence::{self, Context, PostedResult};
use crate::job::{Job, JobState};
use crate::modules::football::rule_for;
use crate::modules::{Decision, FootballParams};
use crate::providers::{hex, FixtureSource};

/// The part of `trayse-resolver prepare`'s output the worker needs, plus
/// the `devnet` field `football-market.ts` adds.
#[derive(Debug, Clone, Deserialize)]
pub struct Registration {
    pub template_id: String,
    pub template_version: u16,
    pub params: FootballParams,
    pub parameters_json: String,
    pub salt: String,
    pub parameter_commitment: String,
    pub earliest_resolution: i64,
    pub devnet: Deployed,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Deployed {
    pub cluster: String,
    pub market: String,
    pub resolution: String,
}

/// What a pass ended with.
#[derive(Debug)]
pub enum Pass {
    /// Call again at this time.
    Due(i64, String),
    /// Waiting for a reviewer's decision.
    Escalated(String),
    /// The outcome is on-chain.
    Posted {
        signature: String,
        evidence_hash: String,
        arweave_id: String,
    },
    /// The record is no longer Registered.
    Closed(String),
}

pub struct Worker<'a> {
    pub rpc: &'a Rpc,
    pub db: &'a Db,
    pub primary: &'a dyn FixtureSource,
    pub secondary: &'a dyn FixtureSource,
    /// The `trayse-signer` executable.
    pub signer: PathBuf,
    /// The resolver key's address (from `trayse-signer --pubkey`).
    pub resolver: String,
    /// Arweave upload key file.
    pub evidence_key: String,
    /// Local copy of each bundle (`<dir>/<hash>.json`).
    pub evidence_dir: PathBuf,
}

fn unhex32(s: &str) -> Result<[u8; 32], String> {
    if s.len() != 64 {
        return Err(format!("expected 32 hex bytes, got {s}"));
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

impl Worker<'_> {
    /// Checks the record against the registration we hold.
    fn verify(&self, reg: &Registration) -> Result<ResolutionState, String> {
        let pda = chain::pubkey(&reg.devnet.resolution)?;
        let rec = chain::record(self.rpc, &pda)?;
        let market = chain::pubkey(&reg.devnet.market)?;
        if rec.market_ref != market.to_bytes() {
            return Err("the record's market_ref is not this market".into());
        }
        if rec.template_id != chain::padded_template_id(&reg.template_id)?
            || rec.template_version != reg.template_version
        {
            return Err("the record names another template version".into());
        }
        let salt = unhex32(&reg.salt)?;
        let pc = trayse_commit::market_params_commitment(reg.parameters_json.as_bytes(), &salt)
            .map_err(|e| format!("{e:?}"))?;
        if rec.parameter_commitment != pc || hex(&pc) != reg.parameter_commitment {
            return Err("the parameters do not match the record's commitment".into());
        }
        if rec.earliest_resolution != reg.earliest_resolution
            || rec.resolve_deadline != reg.params.resolve_deadline
        {
            return Err("the record's timing differs from the registration".into());
        }
        Ok(rec.state)
    }

    fn sign(&self, message: &[u8]) -> Result<[u8; 64], String> {
        let mut child = Command::new(&self.signer)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", self.signer.display()))?;
        {
            use std::io::Write;
            let mut stdin = child.stdin.take().ok_or("signer stdin")?;
            stdin
                .write_all(
                    base64::engine::general_purpose::STANDARD
                        .encode(message)
                        .as_bytes(),
                )
                .map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        let sig = base64::engine::general_purpose::STANDARD
            .decode(String::from_utf8_lossy(&out.stdout).trim())
            .map_err(|e| e.to_string())?;
        sig.try_into()
            .map_err(|_| "signature is not 64 bytes".into())
    }

    /// Builds, stores and uploads the bundle, then posts the result.
    fn post(&self, reg: &Registration, job: &Job) -> Result<Pass, String> {
        let manual = match job.decision() {
            Some(Decision::Escalate { .. }) => Some(
                self.db
                    .decision(&job.resolution)?
                    .ok_or("escalated without a reviewer decision")?,
            ),
            _ => None,
        };
        let rule = rule_for(&reg.template_id, reg.template_version).ok_or("no module")?;
        let ctx = Context {
            cluster: &reg.devnet.cluster,
            spec_sha256: rule.spec_sha256(),
            parameters_json: &reg.parameters_json,
            salt_hex: &reg.salt,
            parameter_commitment_hex: &reg.parameter_commitment,
            signer: &self.resolver,
            // The decision's time, not the clock: a retried pass rebuilds
            // the same bundle and hash, which the signer's ledger requires.
            created_at: decided_at(job, manual.as_ref()),
        };
        let bundle = evidence::build(job, &ctx, manual.as_ref())?;
        let result: PostedResult = serde_json::from_value(bundle["evaluation"]["result"].clone())
            .map_err(|e| e.to_string())?;
        let (bytes, hash) = evidence::seal(&bundle)?;
        let hash_hex = hex(&hash);
        std::fs::create_dir_all(&self.evidence_dir).map_err(|e| e.to_string())?;
        std::fs::write(self.evidence_dir.join(format!("{hash_hex}.json")), &bytes)
            .map_err(|e| e.to_string())?;

        let key = crate::arweave::load_key(&self.evidence_key)?;
        let item = crate::arweave::data_item(
            &key,
            &[
                ("Content-Type", "application/json"),
                ("App-Name", "Trayse"),
                ("Type", "evidence-bundle"),
                ("Evidence-Hash", &hash_hex),
                ("Resolution", &job.resolution),
            ],
            &bytes,
        );
        let receipt = crate::arweave::upload(&item)?;
        self.db.record_evidence(
            &job.resolution,
            &hash_hex,
            &format!("ar://{}", receipt.id),
            true,
            bytes.len(),
        )?;

        let resolver = chain::pubkey(&self.resolver)?;
        let resolution = chain::pubkey(&job.resolution)?;
        let mut last = String::new();
        for _ in 0..3 {
            let message = chain::post_outcome_message(
                &resolver,
                &resolution,
                &reg.template_id,
                reg.template_version,
                result,
                hash,
                self.rpc.latest_blockhash()?,
            )?;
            let sig = self.sign(&message)?;
            let tx = chain::transaction(&message, &sig);
            match self
                .rpc
                .send(&tx)
                .and_then(|s| self.rpc.confirm(&s, Duration::from_secs(60)).map(|_| s))
            {
                Ok(signature) => {
                    self.db
                        .mark_posted(&job.resolution, &hash_hex, &signature)?;
                    return Ok(Pass::Posted {
                        signature,
                        evidence_hash: hash_hex,
                        arweave_id: receipt.id,
                    });
                }
                Err(e) => {
                    last = e;
                    // Another worker may have landed it first.
                    if !matches!(self.verify(reg)?, ResolutionState::Registered) {
                        self.db.mark_closed(&job.resolution)?;
                        return Ok(Pass::Closed(format!("record moved on: {last}")));
                    }
                }
            }
        }
        Err(format!("post_outcome failed: {last}"))
    }

    /// One pass for a registration at time `now`.
    pub fn step(&self, reg: &Registration, now: i64) -> Result<Pass, String> {
        let state = self.verify(reg)?;
        if !matches!(state, ResolutionState::Registered) {
            self.db.mark_closed(&reg.devnet.resolution)?;
            return Ok(Pass::Closed(format!("record state {state:?}")));
        }
        let mut job = match self.db.load_job(&reg.devnet.resolution)? {
            Some(j) => j,
            None => Job::new(
                reg.devnet.market.clone(),
                reg.devnet.resolution.clone(),
                reg.template_id.clone(),
                reg.template_version,
                reg.params.clone(),
                reg.earliest_resolution,
            ),
        };
        job.tick(self.primary, self.secondary, now);
        self.db.save_job(&job, &reg.devnet.cluster)?;
        match &job.state {
            JobState::Waiting { due, why } => Ok(Pass::Due(*due, why.clone())),
            JobState::Decided {
                decision: Decision::Escalate { why },
            } => {
                if self.db.decision(&job.resolution)?.is_some() {
                    self.post(reg, &job)
                } else {
                    Ok(Pass::Escalated(format!("{why:?}")))
                }
            }
            JobState::Decided { .. } => self.post(reg, &job),
        }
    }
}

/// The last read the decision rests on, or the reviewer's decision time.
fn decided_at(job: &Job, manual: Option<&evidence::ManualDecision>) -> i64 {
    let reads = [&job.first, &job.confirm, &job.secondary];
    let last = reads
        .iter()
        .filter_map(|r| r.as_ref()?.as_ref().ok().map(|m| m.read_at))
        .max()
        .unwrap_or(job.earliest_resolution);
    manual.map_or(last, |m| m.decided_at.max(last))
}

/// Reads a registration file.
pub fn load(path: &Path) -> Result<Registration, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
