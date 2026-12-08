//! Evidence bundles (phase 3.4.4, spec §13.4).
//!
//! A bundle is a JSON document, hashed with
//! [`trayse_commit::evidence_bundle_hash`] (RFC 8785 canonical form, then
//! SHA-256): that hash goes on-chain with the outcome. The stored bytes are
//! the canonical form itself, so the hash of the stored file is the
//! on-chain hash and anyone can check it with `sha256sum`.
//!
//! Contents, per §13.4:
//! - the registration, template id, version and specification hash;
//! - the market parameters in clear text, with the salt, so the parameter
//!   commitment can be recomputed;
//! - each source read: provider, request (no credentials: both keys travel
//!   in headers), time, extracted fields and the SHA-256 of the raw
//!   response. Raw responses are not included: whether provider terms allow
//!   republishing is open (U9);
//! - the rule evaluation: inputs and result;
//! - for a manual decision, the reviewer's reasoning and documents;
//! - the resolver software version and the signer.
//!
//! **[Proposed]** field names and the `schema` value `trayse.evidence@1`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::job::Job;
use crate::modules::{Decision, VoidReason};
use crate::providers::ProviderError;
use crate::report::MatchReport;

pub const SCHEMA: &str = "trayse.evidence@1";

/// The result to post, as the program takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum PostedResult {
    Outcome { index: u8 },
    Void { reason: u16 },
}

/// A reviewer's decision on an escalated job (§13.3 step 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualDecision {
    pub reviewer: String,
    pub decided_at: i64,
    pub result: PostedResult,
    /// The template rule or edge case applied, in the reviewer's words.
    pub reasoning: String,
    /// Documents relied on (URLs or citations).
    pub documents: Vec<String>,
}

/// What the bundle is about, beyond the job itself.
pub struct Context<'a> {
    pub cluster: &'a str,
    pub spec_sha256: &'a str,
    /// The committed parameter document (`admission::Prepared::parameters_json`).
    pub parameters_json: &'a str,
    pub salt_hex: &'a str,
    pub parameter_commitment_hex: &'a str,
    /// The key that will sign `post_outcome`.
    pub signer: &'a str,
    pub created_at: i64,
}

/// The software that produced the bundle.
pub fn software() -> String {
    format!(
        "trayse-resolver {}{}",
        env!("CARGO_PKG_VERSION"),
        option_env!("TRAYSE_GIT_SHA")
            .map(|s| format!(" ({s})"))
            .unwrap_or_default()
    )
}

fn read_entry(role: &str, r: &Option<Result<MatchReport, ProviderError>>) -> Option<Value> {
    Some(match r.as_ref()? {
        Ok(m) => json!({
            "role": role,
            "provider": m.provider,
            "request": m.request,
            "read_at": m.read_at,
            "response_sha256": m.response_sha256,
            "extracted": {
                "fixture_id": m.fixture_id,
                "status": crate::modules::status_class(m.status),
                "provider_status": m.provider_status,
                "scheduled_kickoff": m.provider_kickoff,
                "actual_kickoff": m.actual_kickoff,
                "home_team": m.home_team,
                "away_team": m.away_team,
                "competition": m.competition,
                "regulation_score": m.regulation.map(|s| json!({"home": s.home, "away": s.away})),
            },
        }),
        Err(e) => json!({ "role": role, "error": e }),
    })
}

/// The result an automatic decision posts, if it posts one.
pub fn automatic_result(d: &Decision) -> Option<PostedResult> {
    match d {
        Decision::Outcome { index } => Some(PostedResult::Outcome { index: *index }),
        Decision::Void { reason } => Some(PostedResult::Void {
            reason: reason.code(),
        }),
        Decision::Escalate { .. } | Decision::Wait { .. } => None,
    }
}

/// Builds the bundle for a decided job. `manual` is the reviewer's decision
/// when the job escalated; an automatic decision must not have one.
pub fn build(job: &Job, ctx: &Context, manual: Option<&ManualDecision>) -> Result<Value, String> {
    let decision = job.decision().ok_or("the job has no decision yet")?;
    let result = match (automatic_result(decision), manual) {
        (Some(r), None) => r,
        (None, Some(m)) if matches!(decision, Decision::Escalate { .. }) => m.result,
        (Some(_), Some(_)) => return Err("an automatic decision takes no manual record".into()),
        _ => return Err("an escalated job needs a reviewer's decision".into()),
    };
    if let PostedResult::Void { reason } = result {
        if !(1..=7).contains(&reason) {
            return Err(format!("void reason {reason} is not a template reason"));
        }
    }
    let parameters: Value =
        serde_json::from_str(ctx.parameters_json).map_err(|e| format!("parameters_json: {e}"))?;
    let reads: Vec<Value> = [
        read_entry("primary_first", &job.first),
        read_entry("primary_confirmation", &job.confirm),
        read_entry("secondary", &job.secondary),
    ]
    .into_iter()
    .flatten()
    .collect();
    let score = match &job.first {
        Some(Ok(m)) => m
            .regulation
            .map(|s| json!({"home": s.home, "away": s.away})),
        _ => None,
    };
    let void_name = |code: u16| {
        [
            VoidReason::Postponed,
            VoidReason::Abandoned,
            VoidReason::Cancelled,
            VoidReason::Awarded,
            VoidReason::EarlyStart,
            VoidReason::SourceUnavailable,
            VoidReason::FixtureMisidentified,
        ]
        .into_iter()
        .find(|v| v.code() == code)
        .map(VoidReason::name)
    };
    Ok(json!({
        "schema": SCHEMA,
        "registration": {
            "cluster": ctx.cluster,
            "resolution": job.resolution,
            "market": job.market,
        },
        "template": {
            "id": job.template_id,
            "version": job.template_version,
            "spec_sha256": ctx.spec_sha256,
        },
        "parameters": parameters,
        "parameter_salt": ctx.salt_hex,
        "parameter_commitment": ctx.parameter_commitment_hex,
        "reads": reads,
        "evaluation": {
            "rule": format!("{}@{}", job.template_id, job.template_version),
            "inputs": { "regulation_score": score },
            "module_decision": decision,
            "result": result,
            "void_reason": match result {
                PostedResult::Void { reason } => void_name(reason),
                PostedResult::Outcome { .. } => None,
            },
        },
        "manual": manual,
        "model_use": { "evidence_gathering": false, "second_opinion": false },
        "resolver": { "software": software(), "signer": ctx.signer },
        "created_at": ctx.created_at,
    }))
}

/// The canonical bytes to store and their hash (the on-chain evidence
/// hash).
pub fn seal(bundle: &Value) -> Result<(Vec<u8>, [u8; 32]), String> {
    let raw = serde_json::to_vec(bundle).map_err(|e| e.to_string())?;
    let canonical = trayse_commit::jcs::canonicalize(&raw).map_err(|e| format!("{e:?}"))?;
    let hash = trayse_commit::evidence_bundle_hash(&canonical).map_err(|e| format!("{e:?}"))?;
    Ok((canonical, hash))
}
